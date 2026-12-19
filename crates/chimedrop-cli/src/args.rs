//! A tiny, strict argument parser: positionals, `--flag value`, and boolean `--switch`.

use std::collections::HashMap;

pub struct Args {
    pub positional: Vec<String>,
    values: HashMap<String, String>,
    switches: Vec<String>,
}

impl Args {
    /// Parse `raw`; `switch_names` are flags that take no value.
    pub fn parse(raw: &[String], switch_names: &[&str]) -> Result<Self, String> {
        let mut a = Args {
            positional: Vec::new(),
            values: HashMap::new(),
            switches: Vec::new(),
        };
        let mut it = raw.iter();
        while let Some(arg) = it.next() {
            if let Some(name) = arg
                .strip_prefix("--")
                .or_else(|| arg.strip_prefix('-').filter(|n| n.len() == 1))
            {
                let name = if name == "o" { "out" } else { name };
                if switch_names.contains(&name) {
                    a.switches.push(name.to_string());
                } else {
                    let v = it.next().ok_or_else(|| format!("--{name} needs a value"))?;
                    a.values.insert(name.to_string(), v.clone());
                }
            } else {
                a.positional.push(arg.clone());
            }
        }
        Ok(a)
    }

    pub fn has(&self, name: &str) -> bool {
        self.switches.iter().any(|s| s == name)
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        self.values.get(name).map(String::as_str)
    }

    pub fn num<T: std::str::FromStr>(&self, name: &str, default: T) -> Result<T, String> {
        match self.get(name) {
            None => Ok(default),
            Some(v) => v
                .parse()
                .map_err(|_| format!("--{name}: '{v}' is not a valid number")),
        }
    }

    /// Fail on flags the command does not know (catches typos like --trails).
    pub fn only(&self, allowed: &[&str]) -> Result<(), String> {
        for k in self.values.keys().chain(self.switches.iter()) {
            if !allowed.contains(&k.as_str()) {
                return Err(format!("unknown option --{k}"));
            }
        }
        Ok(())
    }
}
