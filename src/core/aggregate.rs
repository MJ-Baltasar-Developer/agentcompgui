//! Pure aggregation of many testers' comparisons ("All testers" view).

use super::model::{Agent, Comparison, Usage};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq)]
pub struct Stat {
    pub mean: f64,
    pub min: u64,
    pub max: u64,
    pub n: usize,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct StatSet {
    pub total: Option<Stat>,
    pub output: Option<Stat>,
    pub context_used: Option<Stat>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Aggregate {
    pub prompt_set: String,
    /// Distinct comparisons that contributed at least one value (each counts once).
    pub comparisons: usize,
    /// Distinct tester names among those comparisons; all blank names count once as "anonymous".
    pub distinct_testers: usize,
    /// Key: (agent, prompt_no). `prompt_no` 0 holds session-totals-only runs.
    pub cells: BTreeMap<(Agent, u32), StatSet>,
}

fn stat(values: &[u64]) -> Option<Stat> {
    let min = *values.iter().min()?;
    let max = *values.iter().max()?;
    let sum: f64 = values.iter().map(|&v| v as f64).sum();
    Some(Stat { mean: sum / values.len() as f64, min, max, n: values.len() })
}

#[derive(Default)]
struct Values {
    total: Vec<u64>,
    output: Vec<u64>,
    context: Vec<u64>,
}

pub fn aggregate(comps: &[Comparison], prompt_set: &str, include_warned: bool) -> Aggregate {
    let mut raw: BTreeMap<(Agent, u32), Values> = BTreeMap::new();
    let mut contributors: BTreeSet<usize> = BTreeSet::new();

    for (idx, comp) in comps.iter().enumerate().filter(|(_, c)| c.prompt_set == prompt_set) {
        for run in &comp.runs {
            if !include_warned && !run.is_clean() {
                continue;
            }
            // Session-totals-only runs have no per-prompt split: fold into prompt 0.
            let mut per_prompt: BTreeMap<u32, Usage> = BTreeMap::new();
            for s in &run.steps {
                let no = if run.session_totals_only { 0 } else { s.prompt_no };
                per_prompt.entry(no).or_default().add(&s.usage);
            }
            for (no, u) in per_prompt {
                let v = raw.entry((run.agent, no)).or_default();
                let mut used = false;
                if let Some(t) = u.complete_total() {
                    v.total.push(t);
                    used = true;
                }
                if let Some(o) = u.output {
                    v.output.push(o);
                    used = true;
                }
                if let Some(c) = u.context_used {
                    v.context.push(c);
                    used = true;
                }
                if used {
                    contributors.insert(idx);
                }
            }
        }
    }

    let cells = raw
        .into_iter()
        .filter_map(|(k, v)| {
            let set = StatSet {
                total: stat(&v.total),
                output: stat(&v.output),
                context_used: stat(&v.context),
            };
            (set != StatSet::default()).then_some((k, set))
        })
        .collect();

    let names: BTreeSet<Option<&str>> = contributors
        .iter()
        .map(|&i| Some(comps[i].tester.trim()).filter(|t| !t.is_empty()))
        .collect();

    Aggregate {
        prompt_set: prompt_set.to_string(),
        comparisons: contributors.len(),
        distinct_testers: names.len(),
        cells,
    }
}
