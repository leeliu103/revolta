//! The matrix multiply, which reads its operands from every lane of a wave and writes its
//! result to every lane.

use revolta_expr::symbolic_full::{ExprArena, ExprId, Type, Width};

use crate::ir::Vgpr;

use super::EvalError;
use super::wave::{LANES, WaveRegisters};

/// `v_wmma_f32_16x16x16_f16`: D[i][j] = C[i][j] + sum_k A[i][k] * B[k][j], with f16 `A` and `B`,
/// whose halves are exact reals, and f32 `C` and `D` (RDNA 4 guide 7.12.2, wave32). Every
/// source is read before `dst` is written, as `dst` may also be the accumulator.
pub(super) fn execute_wmma_16x16x16_f16(
    arena: &mut ExprArena,
    registers: &mut WaveRegisters,
    dst: [Vgpr; 8],
    src_a: [Vgpr; 4],
    src_b: [Vgpr; 4],
    src_c: [Vgpr; 8],
) -> Result<(), EvalError> {
    const N: usize = 16;

    // Lane and element index holding A[x][k] or B[k][x]: bit 2 of k selects the half of the
    // wave's lanes, its other bits the element.
    let operand_location = |x: usize, k: usize| (x + N * (k >> 2 & 1), 4 * (k >> 3) + (k & 3));

    // Lane and accumulator register holding C[i][j] or D[i][j].
    let accumulator_location = |i: usize, j: usize| (N * (i / 8) + j, i % 8);

    let a = read_f16_wave(arena, registers, src_a)?;
    let b = read_f16_wave(arena, registers, src_b)?;
    let c = src_c
        .into_iter()
        .map(|reg| read_wave(arena, registers, reg))
        .collect::<Result<Vec<_>, _>>()?;

    let mut results = Vec::with_capacity(N * N);
    for i in 0..N {
        for j in 0..N {
            let (lane, reg) = accumulator_location(i, j);
            let mut sum = c[reg][lane];
            for k in 0..N {
                let (a_lane, a_element) = operand_location(i, k);
                let (b_lane, b_element) = operand_location(j, k);
                sum = arena.fma(
                    Type::Float(Width(32)),
                    a[a_lane][a_element],
                    b[b_lane][b_element],
                    sum,
                );
            }
            results.push((lane, reg, sum));
        }
    }

    for (lane, reg, value) in results {
        registers.write_vgpr(lane, dst[reg], value)?;
    }
    Ok(())
}

/// Read `reg` as an f32 operand in every lane.
fn read_wave(
    arena: &mut ExprArena,
    registers: &WaveRegisters,
    reg: Vgpr,
) -> Result<Vec<ExprId>, EvalError> {
    (0..LANES)
        .map(|lane| registers.read_f32(arena, lane, reg))
        .collect()
}

/// Each lane's eight f16 values in four registers, low half first.
fn read_f16_wave(
    arena: &mut ExprArena,
    registers: &WaveRegisters,
    regs: [Vgpr; 4],
) -> Result<Vec<[ExprId; 8]>, EvalError> {
    (0..LANES)
        .map(|lane| {
            let mut values = [None; 8];
            for (r, reg) in regs.into_iter().enumerate() {
                let [low, high] = registers.read_f16_halves(arena, lane, reg)?;
                values[2 * r] = Some(low);
                values[2 * r + 1] = Some(high);
            }
            Ok(values.map(|value| value.expect("every half was read")))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::word::Word;

    const A: [Vgpr; 4] = [Vgpr(10), Vgpr(11), Vgpr(12), Vgpr(13)];
    const B: [Vgpr; 4] = [Vgpr(14), Vgpr(15), Vgpr(16), Vgpr(17)];

    fn tuple(first: u8) -> [Vgpr; 8] {
        std::array::from_fn(|i| Vgpr(first + i as u8))
    }

    /// A wave whose registers hold `a[16 * i + k]` where the instruction reads A[i][k],
    /// `b[16 * k + j]` where it reads B[k][j], and zero in v[0:7].
    fn operands(arena: &mut ExprArena) -> WaveRegisters {
        let (a, b) = (arena.intern_string("a"), arena.intern_string("b"));
        let zero = arena.int(0);
        let mut registers = WaveRegisters::default();
        for lane in 0..LANES {
            // The lane's row of A or column of B, and the k of each register's low half.
            let x = lane as u64 % 16;
            for (r, regs) in A.into_iter().zip(B).enumerate() {
                let k = (8 * (r / 2) + 4 * (lane / 16) + 2 * (r % 2)) as u64;
                let a_word = Word::F16 {
                    low: arena.input_element(a, 16 * x + k),
                    high: arena.input_element(a, 16 * x + k + 1),
                };
                let b_word = Word::F16 {
                    low: arena.input_element(b, 16 * k + x),
                    high: arena.input_element(b, 16 * (k + 1) + x),
                };
                let (regs, words) = ([regs.0, regs.1], [a_word, b_word]);
                registers.start_vector_load(lane, &regs, &words).unwrap();
            }
            for reg in tuple(0) {
                registers.write_vgpr(lane, reg, zero).unwrap();
            }
        }
        registers.finish_vector_load(&A);
        registers.finish_vector_load(&B);
        registers
    }

    /// Row `i` of A times column `j` of B added to `sum`, as printed.
    fn product(i: usize, j: usize, sum: &str) -> String {
        (0..16).fold(sum.to_owned(), |sum, k| {
            format!("fma(a[{}], b[{}], {sum})", 16 * i + k, 16 * k + j)
        })
    }

    #[test]
    fn multiplies_the_matrices_a_wave_holds() {
        let mut arena = ExprArena::new();
        let mut registers = operands(&mut arena);
        let (c, d) = (tuple(0), tuple(20));
        execute_wmma_16x16x16_f16(&mut arena, &mut registers, d, A, B, c).unwrap();

        // D[i][j] is in lane 16 * (i / 8) + j of the result's register i % 8.
        for i in 0..16 {
            for j in 0..16 {
                let element = registers.read_vgpr(16 * (i / 8) + j, d[i % 8]).unwrap();
                assert_eq!(arena.display_expr(element), product(i, j, "0"));
            }
        }
    }

    #[test]
    fn accumulates_in_place_and_rejects_a_source_that_is_not_f16() {
        let mut arena = ExprArena::new();
        let mut registers = operands(&mut arena);
        let c = tuple(0);
        let mut multiply = |registers: &mut WaveRegisters| {
            execute_wmma_16x16x16_f16(&mut arena, registers, c, A, B, c)
        };

        multiply(&mut registers).unwrap();
        multiply(&mut registers).unwrap();
        let twice = registers.read_vgpr(21, c[1]).unwrap();

        // A symbolic word's bits are unknown.
        registers.write_vgpr(3, B[2], twice).unwrap();
        let symbolic = EvalError::NotF16 { lane: 3, reg: B[2] };
        assert_eq!(multiply(&mut registers), Err(symbolic));
        // Lane 21 of the second register holds D[9][5].
        assert_eq!(
            arena.display_expr(twice),
            product(9, 5, &product(9, 5, "0"))
        );
    }
}
