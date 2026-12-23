//! Parse Clang RDNA 4 kernels into opcodes, operands, and launch settings.

use std::collections::BTreeMap;

use super::ast::{Instruction, Kernel, Operand, RegFile};

/// A statement's first word and the rest.
fn word(line: &str) -> (&str, &str) {
    line.split_once(char::is_whitespace)
        .map_or((line, ""), |(head, tail)| (head, tail.trim()))
}

/// Parse an unsigned decimal or hexadecimal integer.
fn integer(text: &str) -> Option<u64> {
    match text.strip_prefix("0x") {
        Some(hex) => u64::from_str_radix(hex, 16).ok(),
        None => text.parse().ok(),
    }
}

/// The inline float constants RDNA 4 encodes without a literal, as Clang prints them.
const INLINE_FLOATS: [f32; 8] = [0.5, -0.5, 1.0, -1.0, 2.0, -2.0, 4.0, -4.0];

/// Parse one operation: an opcode and its comma-separated operands.
fn operation(text: &str) -> Result<Instruction, String> {
    let (opcode, rest) = word(text);
    // A delay hint, the counters of an ALU wait and the scope of a cache invalidation change no
    // modeled state, so these operands are not read.
    let unread = matches!(opcode, "s_delay_alu" | "s_wait_alu" | "global_inv");
    let rest = if unread { "" } else { rest };

    if rest.contains(',') && rest.split(',').any(|piece| piece.trim().is_empty()) {
        return Err(format!("empty operand in {text:?}"));
    }
    // Keep a register range such as s[0:1] in one operand.
    let mut in_brackets = false;
    let operands = rest
        .split(|ch: char| {
            match ch {
                '[' | '(' => in_brackets = true,
                ']' | ')' => in_brackets = false,
                _ => {}
            }
            !in_brackets && matches!(ch, ',' | ' ' | '\t')
        })
        .filter(|piece| !piece.is_empty())
        .map(|piece| {
            operand(piece).ok_or_else(|| format!("unsupported operand {piece:?} in {text:?}"))
        })
        .collect::<Result<_, _>>()?;
    Ok(Instruction {
        opcode: opcode.into(),
        operands,
        second: None,
    })
}

/// Parse a signed decimal or hexadecimal integer.
fn signed_integer(text: &str) -> Option<i64> {
    match text.strip_prefix('-') {
        Some(magnitude) => i64::try_from(integer(magnitude)?).ok()?.checked_neg(),
        None => i64::try_from(integer(text)?).ok(),
    }
}

/// Parse a register, register range, or integer.
fn operand(text: &str) -> Option<Operand> {
    if let Some(value) = signed_integer(text) {
        return Some(Operand::Imm(value));
    }
    if let Some(offset) = text.strip_prefix("offset:") {
        return signed_integer(offset).map(Operand::Offset);
    }
    if text.starts_with(".L") {
        return Some(Operand::Label(text.into()));
    }
    if let Some(index) = text.strip_prefix('v').and_then(|v| v.strip_suffix(".l")) {
        return index.parse().ok().map(Operand::LowHalf);
    }
    if text.contains('.') {
        let value = text.parse::<f32>().ok()?;
        return INLINE_FLOATS
            .contains(&value)
            .then_some(Operand::InlineFloat(value.to_bits()));
    }
    if text == "vcc_lo" {
        return Some(Operand::VccLo);
    }
    if text == "null" {
        return Some(Operand::Null);
    }
    if text == "off" {
        return Some(Operand::Off);
    }
    if text == "offen" {
        return Some(Operand::Offen);
    }
    if let Some(index) = text.strip_prefix("ttmp") {
        let index = index.parse().ok().filter(|index| *index < 16)?;
        return Some(Operand::Ttmp(index));
    }
    let file = match text.chars().next()? {
        's' => RegFile::Scalar,
        'v' => RegFile::Vector,
        _ => return None,
    };
    let rest = &text[1..];
    let (first, last): (u32, u32) = match rest.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
        Some(range) => {
            let (first, last) = range.split_once(':')?;
            (first.parse().ok()?, last.parse().ok()?)
        }
        None => {
            let index = rest.parse().ok()?;
            (index, index)
        }
    };
    (first <= last).then_some(Operand::Reg { file, first, last })
}

pub fn parse_kernel(source: &str, name: &str) -> Result<Kernel, String> {
    // Clang uses `;` for assembly comments.
    let lines: Vec<&str> = source
        .lines()
        .map(|line| line.split_once(';').map_or(line, |(code, _)| code).trim())
        .filter(|line| !line.is_empty())
        .collect();

    // Read the GPU target declared for this assembly file.
    let target = lines
        .iter()
        .find_map(|line| match word(line) {
            (".amdgcn_target", rest) => Some(rest),
            _ => None,
        })
        .ok_or("missing .amdgcn_target")?;
    let target = target
        .strip_prefix('"')
        .and_then(|value| value.strip_suffix('"'))
        .filter(|value| !value.contains('"'))
        .ok_or("expected one quoted string after .amdgcn_target")?
        .to_string();

    // The instruction body ends at a section switch or function-end label.
    let entry = lines
        .iter()
        .position(|line| line.strip_suffix(':') == Some(name))
        .ok_or_else(|| format!("kernel {name:?} not found"))?;
    let mut instructions = Vec::new();
    let mut labels = BTreeMap::new();
    for line in &lines[entry + 1..] {
        let (opcode, _) = word(line);
        if opcode == ".section" || opcode.starts_with(".Lfunc_end") {
            break;
        }
        // Debug-info directives emit no code.
        if opcode.starts_with(".cfi_") {
            continue;
        }
        let label = line
            .strip_suffix(':')
            .filter(|label| label.starts_with(".L"));
        if let Some(label) = label {
            if labels
                .insert(label.to_owned(), instructions.len())
                .is_some()
            {
                return Err(format!("duplicate label {label:?}"));
            }
            continue;
        }
        if opcode.starts_with('.') || line.ends_with(':') {
            return Err(format!("unsupported statement {line:?}"));
        }

        // A dual instruction is one instruction of two operations, `first :: second`.
        let instruction = match line.split_once("::") {
            Some((first, second)) => Instruction {
                second: Some(Box::new(operation(second.trim())?)),
                ..operation(first.trim())?
            },
            None => operation(line)?,
        };
        instructions.push(instruction);
    }

    // Read launch settings from the kernel's separate descriptor block.
    let start = lines
        .iter()
        .position(|line| word(line) == (".amdhsa_kernel", name))
        .ok_or_else(|| format!("missing .amdhsa_kernel {name}"))?;
    let mut descriptor = BTreeMap::new();
    for line in &lines[start + 1..] {
        if *line == ".end_amdhsa_kernel" {
            return Ok(Kernel {
                name: name.into(),
                target,
                instructions,
                labels,
                descriptor,
            });
        }

        let (head, value) = word(line);
        // The instruction prefetch size is an assembler expression and only a performance hint.
        if head == ".amdhsa_inst_pref_size" {
            continue;
        }
        match (head.strip_prefix(".amdhsa_"), value.parse::<u64>()) {
            (Some(setting), Ok(value)) => {
                if descriptor.insert(setting.into(), value).is_some() {
                    return Err(format!("duplicate descriptor setting {head:?}"));
                }
            }
            _ => {
                return Err(format!(
                    "expected a numeric .amdhsa_ setting, found {line:?}"
                ));
            }
        }
    }
    Err("missing .end_amdhsa_kernel".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use Operand::{Imm, Reg};

    const COPY: &str = include_str!("../../../../revolta_pipeline/tests/rdna4/success/copy.s");

    fn sgpr(first: u32, last: u32) -> Operand {
        Reg {
            file: RegFile::Scalar,
            first,
            last,
        }
    }

    fn vgpr(index: u32) -> Operand {
        Reg {
            file: RegFile::Vector,
            first: index,
            last: index,
        }
    }

    fn instr(opcode: &str, operands: &[Operand]) -> Instruction {
        Instruction {
            opcode: opcode.into(),
            operands: operands.to_vec(),
            second: None,
        }
    }

    #[test]
    fn parses_the_compiled_copy_kernel() {
        let kernel = parse_kernel(COPY, "copy").unwrap();
        assert_eq!(kernel.target, "amdgcn-amd-amdhsa--gfx1201");

        assert_eq!(
            kernel.instructions,
            [
                instr("s_load_b128", &[sgpr(0, 3), sgpr(0, 1), Imm(0)]),
                instr("v_lshlrev_b32_e32", &[vgpr(0), Imm(2), vgpr(0)]),
                instr("s_wait_kmcnt", &[Imm(0)]),
                instr("global_load_b32", &[vgpr(1), vgpr(0), sgpr(0, 1)]),
                instr("s_wait_loadcnt", &[Imm(0)]),
                instr("global_store_b32", &[vgpr(0), vgpr(1), sgpr(2, 3)]),
                instr("s_endpgm", &[]),
            ]
        );

        assert_eq!(kernel.descriptor["kernarg_size"], 16);
        assert_eq!(kernel.descriptor["wavefront_size32"], 1);
        assert_eq!(kernel.descriptor["next_free_vgpr"], 2);
    }

    #[test]
    fn parses_a_dual_instruction_as_one_instruction() {
        let dual = "v_dual_mov_b32 v1, 1.0 :: v_dual_lshlrev_b32 v0, 2, v0";
        let source = COPY.replace("v_lshlrev_b32_e32 v0, 2, v0", dual);
        let kernel = parse_kernel(&source, "copy").unwrap();

        let one = Operand::InlineFloat(1.0f32.to_bits());
        let second = instr("v_dual_lshlrev_b32", &[vgpr(0), Imm(2), vgpr(0)]);
        let first = Instruction {
            second: Some(Box::new(second)),
            ..instr("v_dual_mov_b32", &[vgpr(1), one])
        };

        assert_eq!(kernel.instructions.len(), 7);
        assert_eq!(kernel.instructions[1], first);
    }

    #[test]
    fn splits_operands_at_commas_and_spaces() {
        let load = "global_load_b32 v1, v0, s[0:1]";
        let source = COPY.replace(load, "global_load_b32 v1, v0, s[0:1] offset:40");
        let kernel = parse_kernel(&source, "copy").unwrap();

        let operands = [vgpr(1), vgpr(0), sgpr(0, 1), Operand::Offset(40)];
        assert_eq!(kernel.instructions[3], instr("global_load_b32", &operands));
    }

    #[test]
    fn parses_a_trap_temporary_register() {
        let shift = "v_lshlrev_b32_e32 v0, 2, v0";
        let source = COPY.replace(shift, "v_mov_b32_e32 v1, ttmp9");
        let kernel = parse_kernel(&source, "copy").unwrap();

        let operands = [vgpr(1), Operand::Ttmp(9)];
        assert_eq!(kernel.instructions[1], instr("v_mov_b32_e32", &operands));
    }

    #[test]
    fn parses_the_low_half_of_a_vgpr() {
        assert_eq!(operand("v32.l"), Some(Operand::LowHalf(32)));
        assert_eq!(operand("v32.h"), None);
        assert_eq!(operand("s32.l"), None);
        assert_eq!(operand("v[2:3].l"), None);
    }

    #[test]
    fn parses_the_condition_code_of_a_wave_of_32_lanes() {
        let shift = "v_lshlrev_b32_e32 v0, 2, v0";
        let source = COPY.replace(shift, "v_cmp_gt_f32_e32 vcc_lo, 0xc2fc0000, v1");
        let kernel = parse_kernel(&source, "copy").unwrap();

        let operands = [Operand::VccLo, Operand::Imm(0xc2fc_0000), vgpr(1)];
        let compare = instr("v_cmp_gt_f32_e32", &operands);
        assert_eq!(kernel.instructions[1], compare);
    }

    #[test]
    fn parses_off_in_place_of_a_base() {
        let load = "global_load_b32 v1, v0, s[0:1]";
        let source = COPY.replace(load, "global_load_b32 v1, v[2:3], off offset:-4");
        let kernel = parse_kernel(&source, "copy").unwrap();

        let pair = Reg {
            file: RegFile::Vector,
            first: 2,
            last: 3,
        };
        let operands = [vgpr(1), pair, Operand::Off, Operand::Offset(-4)];
        assert_eq!(kernel.instructions[3], instr("global_load_b32", &operands));
    }

    #[test]
    fn parses_the_offen_flag() {
        let load = "global_load_b32 v1, v0, s[0:1]";
        let source = COPY.replace(load, "buffer_load_b32 v1, v0, s[4:7], null offen offset:8");
        let kernel = parse_kernel(&source, "copy").unwrap();

        let resource = sgpr(4, 7);
        let modifiers = [Operand::Null, Operand::Offen, Operand::Offset(8)];
        let operands = [&[vgpr(1), vgpr(0), resource], &modifiers[..]].concat();
        assert_eq!(kernel.instructions[3], instr("buffer_load_b32", &operands));
    }

    #[test]
    fn parses_the_null_register() {
        let shift = "v_lshlrev_b32_e32 v0, 2, v0";
        let source = COPY.replace(shift, "v_add_co_u32 v1, null, v0, 4");
        let kernel = parse_kernel(&source, "copy").unwrap();

        let operands = [vgpr(1), Operand::Null, vgpr(0), Operand::Imm(4)];
        assert_eq!(kernel.instructions[1], instr("v_add_co_u32", &operands));
    }

    #[test]
    fn parses_the_inline_float_constants() {
        let float = |value: f32| Some(Operand::InlineFloat(value.to_bits()));

        assert_eq!(operand("1.0"), float(1.0));
        assert_eq!(operand("-0.5"), float(-0.5));
        assert_eq!(operand("1.5"), None);
    }

    #[test]
    fn a_label_names_the_instruction_it_precedes() {
        let branch = ".LBB0_1: ; a loop header\n\ts_cbranch_scc1 .LBB0_1";
        let source = COPY.replace("\tv_lshlrev_b32_e32 v0, 2, v0", branch);
        let kernel = parse_kernel(&source, "copy").unwrap();

        assert_eq!(kernel.labels, BTreeMap::from([(".LBB0_1".into(), 1)]));
        let target = [Operand::Label(".LBB0_1".into())];
        assert_eq!(kernel.instructions[1], instr("s_cbranch_scc1", &target));

        let twice = source.replace("\ts_cbranch_scc1", ".LBB0_1:\n\ts_cbranch_scc1");
        assert_eq!(
            parse_kernel(&twice, "copy").unwrap_err(),
            "duplicate label \".LBB0_1\""
        );
    }

    #[test]
    fn rejects_what_it_cannot_represent() {
        let with_body =
            |body: &str| COPY.replace("\ts_endpgm\n", &format!("\t{body}\n\ts_endpgm\n"));

        assert_eq!(
            parse_kernel(&with_body("s_mov_b32 s2, ttmp16"), "copy").unwrap_err(),
            "unsupported operand \"ttmp16\" in \"s_mov_b32 s2, ttmp16\""
        );
        assert_eq!(
            parse_kernel(&with_body(".long 0xbf9f0000"), "copy").unwrap_err(),
            "unsupported statement \".long 0xbf9f0000\""
        );
        // Only Clang's local `.L` labels can mark a branch target.
        assert_eq!(
            parse_kernel(&with_body("loop:"), "copy").unwrap_err(),
            "unsupported statement \"loop:\""
        );
        assert_eq!(
            parse_kernel(COPY, "missing").unwrap_err(),
            "kernel \"missing\" not found"
        );
    }
}
