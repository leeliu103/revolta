//! Track which workgroup of a launch stores each output element.

use std::collections::BTreeMap;
use std::fmt;

/// The output elements the workgroups of a launch have stored so far, each with the first
/// workgroup to store it.
#[derive(Debug, Default)]
pub(crate) struct StoredElements {
    first_to_store: BTreeMap<String, BTreeMap<u64, u32>>,
}

/// An output element that two workgroups of a launch both store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreConflict {
    pub array: String,
    pub index: u64,
    /// The first workgroup to store the element and a later one that stores it too.
    pub workgroups: [u32; 2],
}

impl StoredElements {
    /// Add the elements of `outputs`, which `workgroup` stored. The workgroups of a launch run
    /// at once, so an element that an earlier one stored is a conflict, equal values included.
    pub(crate) fn record<T>(
        &mut self,
        workgroup: u32,
        outputs: &[(String, Vec<(u64, T)>)],
    ) -> Result<(), StoreConflict> {
        for (array, elements) in outputs {
            let first_to_store = self.first_to_store.entry(array.clone()).or_default();

            for (index, _) in elements {
                let first = *first_to_store.entry(*index).or_insert(workgroup);
                if first != workgroup {
                    let (array, index) = (array.clone(), *index);
                    let workgroups = [first, workgroup];
                    return Err(StoreConflict {
                        array,
                        index,
                        workgroups,
                    });
                }
            }
        }

        Ok(())
    }

    /// The indices of the elements stored in `array`, ascending.
    pub(crate) fn indices<'a>(&'a self, array: &str) -> impl Iterator<Item = u64> + 'a {
        let stored = self.first_to_store.get(array);
        stored.into_iter().flat_map(|stored| stored.keys().copied())
    }
}

impl fmt::Display for StoreConflict {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [first, later] = self.workgroups;
        let (array, index) = (&self.array, self.index);
        write!(
            f,
            "workgroups {first} and {later} both store {array}[{index}]"
        )
    }
}
