//! `config/highspeed-rail.json5`, read the way High-Speed Rail's `HighspeedConfigParser` reads it.
use crate::json5::{self, Value};
use std::collections::HashMap;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PerBlock {
    pub old_max_speed: Option<i32>,
    pub max_speed: Option<i32>,
    pub boost_factor: Option<f64>,
    pub boost_slow_factor: Option<f64>,
    pub boost_slow_threshold: Option<f64>,
    pub halt_threshold: Option<f64>,
    pub halt_factor: Option<f64>,
    pub slowdown_factor_occupied: Option<f64>,
    pub slowdown_factor_empty: Option<f64>,
}

impl PerBlock {
    /// `mergeConfigs`: each setting of `self`, else the base's.
    fn over(self, base: &PerBlock) -> PerBlock {
        PerBlock {
            old_max_speed: self.old_max_speed.or(base.old_max_speed),
            max_speed: self.max_speed.or(base.max_speed),
            boost_factor: self.boost_factor.or(base.boost_factor),
            boost_slow_factor: self.boost_slow_factor.or(base.boost_slow_factor),
            boost_slow_threshold: self.boost_slow_threshold.or(base.boost_slow_threshold),
            halt_threshold: self.halt_threshold.or(base.halt_threshold),
            halt_factor: self.halt_factor.or(base.halt_factor),
            slowdown_factor_occupied: self
                .slowdown_factor_occupied
                .or(base.slowdown_factor_occupied),
            slowdown_factor_empty: self.slowdown_factor_empty.or(base.slowdown_factor_empty),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub default_block: Option<PerBlock>,
    /// None when the file has no `blocks` list: every block then uses the defaults.
    pub blocks: Option<HashMap<String, PerBlock>>,
    pub speedometer: bool,
    pub true_speedometer: bool,
    pub ice_boats: bool,
    pub force_new_physics: bool,
}

impl Config {
    /// `HighspeedService.getPerBlockConfig`: the settings for a rail built on `block`.
    pub fn per_block(&self, block: &str) -> Option<&PerBlock> {
        match &self.blocks {
            None => self.default_block.as_ref(),
            Some(blocks) => blocks.get(block).or(self.default_block.as_ref()),
        }
    }
}

/// Adds `minecraft:` to an id without a namespace, as `Identifier.parse` does.
fn block_id(id: &str) -> String {
    if id.contains(':') {
        id.to_owned()
    } else {
        format!("minecraft:{id}")
    }
}

fn fields<'a>(v: &'a Value, path: &str) -> Result<&'a [(String, Value)], String> {
    match v {
        Value::Object(f) => Ok(f),
        _ => Err(format!("{path} must be an object")),
    }
}

fn opt_f64(v: &Value, path: &str) -> Result<Option<f64>, String> {
    match v {
        Value::Null => Ok(None),
        Value::Number(n) => Ok(Some(*n)),
        _ => Err(format!("{path} must be a number")),
    }
}

fn opt_i32(v: &Value, path: &str) -> Result<Option<i32>, String> {
    match opt_f64(v, path)? {
        None => Ok(None),
        Some(n) if n.fract() == 0.0 && n.abs() <= f64::from(i32::MAX) => Ok(Some(n as i32)),
        Some(_) => Err(format!("{path} must be an integer")),
    }
}

fn opt_bool(v: &Value, path: &str) -> Result<Option<bool>, String> {
    match v {
        Value::Null => Ok(None),
        Value::Bool(b) => Ok(Some(*b)),
        _ => Err(format!("{path} must be true or false")),
    }
}

fn strings(v: &Value, path: &str) -> Result<Option<Vec<String>>, String> {
    match v {
        Value::Null => Ok(None),
        Value::Array(items) => items
            .iter()
            .map(|i| match i {
                Value::String(s) => Ok(s.clone()),
                _ => Err(format!("{path} must hold only strings")),
            })
            .collect::<Result<_, _>>()
            .map(Some),
        _ => Err(format!("{path} must be a list")),
    }
}

/// A block entry: its settings, and the ids it names (`blockIds`, or the legacy `blockId`).
fn per_block(v: &Value, path: &str) -> Result<(PerBlock, Option<Vec<String>>), String> {
    let mut out = PerBlock::default();
    let mut ids = None;
    for (key, value) in fields(v, path)? {
        let at = format!("{path}.{key}");
        match key.as_str() {
            "blockIds" => ids = strings(value, &at)?,
            "blockId" => {
                if let Value::String(s) = value {
                    ids.get_or_insert_with(Vec::new).push(s.clone());
                } else if *value != Value::Null {
                    return Err(format!("{at} must be a string"));
                }
            }
            "oldMaxSpeed" | "cartSpeed" | "speedLimit" => out.old_max_speed = opt_i32(value, &at)?,
            "maxSpeed" => out.max_speed = opt_i32(value, &at)?,
            "boostFactor" => out.boost_factor = opt_f64(value, &at)?,
            "boostSlowFactor" => out.boost_slow_factor = opt_f64(value, &at)?,
            "boostSlowThreshold" => out.boost_slow_threshold = opt_f64(value, &at)?,
            "haltThreshold" => out.halt_threshold = opt_f64(value, &at)?,
            "haltFactor" => out.halt_factor = opt_f64(value, &at)?,
            "slowdownFactorOccupied" => out.slowdown_factor_occupied = opt_f64(value, &at)?,
            "slowdownFactorEmpty" => out.slowdown_factor_empty = opt_f64(value, &at)?,
            _ => return Err(format!("Unexpected configuration names at: {at}")),
        }
    }
    Ok((out, ids))
}

pub fn parse(text: &str) -> Result<Config, String> {
    let root = json5::parse(text)?;
    let mut defaults = None;
    let mut legacy_limit = None;
    let mut blocks_value = None;
    let (mut speedometer, mut true_speedometer, mut ice_boats, mut force) = (None, None, None, None);
    for (key, value) in fields(&root, "$")? {
        let at = format!("$.{key}");
        match key.as_str() {
            "defaults" if *value != Value::Null => defaults = Some(per_block(value, &at)?.0),
            "defaults" => {}
            "defaultSpeedLimit" => legacy_limit = opt_i32(value, &at)?,
            "blocks" => blocks_value = Some(value),
            "isSpeedometerEnabled" => speedometer = opt_bool(value, &at)?,
            "isTrueSpeedometerEnabled" => true_speedometer = opt_bool(value, &at)?,
            "isIceBoatsEnabled" => ice_boats = opt_bool(value, &at)?,
            "isNewMinecartPhysicsForceEnabled" => force = opt_bool(value, &at)?,
            _ => return Err(format!("Unexpected configuration names at: {at}")),
        }
    }
    let default_block = defaults.or_else(|| {
        legacy_limit.map(|limit| PerBlock {
            old_max_speed: Some(limit),
            ..PerBlock::default()
        })
    });
    let blocks = match blocks_value {
        None | Some(Value::Null) => None,
        Some(Value::Array(entries)) => {
            let mut map = HashMap::new();
            for (i, entry) in entries.iter().enumerate() {
                let path = format!("$.blocks[{i}]");
                let (settings, ids) = per_block(entry, &path)?;
                let ids =
                    ids.ok_or_else(|| "blockIds must be set in 'blocks' configurations".to_owned())?;
                let merged = match &default_block {
                    Some(base) => settings.over(base),
                    None => settings,
                };
                for id in ids {
                    map.insert(block_id(&id), merged.clone());
                }
            }
            Some(map)
        }
        Some(_) => return Err("$.blocks must be a list".to_owned()),
    };
    Ok(Config {
        default_block,
        blocks,
        speedometer: speedometer.unwrap_or(true),
        true_speedometer: true_speedometer.unwrap_or(false),
        ice_boats: ice_boats.unwrap_or(false),
        force_new_physics: force.unwrap_or(false),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_file_parses_as_the_java_mod_reads_it() {
        let c = parse(crate::default_config::DEFAULT_CONFIG).unwrap();
        let gravel = c.per_block("minecraft:gravel").unwrap();
        assert_eq!(gravel.old_max_speed, Some(40));
        assert_eq!(gravel.max_speed, Some(200));
        assert_eq!(gravel.boost_factor, Some(0.06));
        assert_eq!(c.per_block("minecraft:stone").unwrap().max_speed, Some(8));
        assert_eq!(c.per_block("minecraft:slime_block").unwrap().max_speed, Some(4));
        assert!(c.speedometer && !c.true_speedometer && !c.ice_boats && !c.force_new_physics);
    }

    #[test]
    fn a_typo_is_refused() {
        assert!(parse("{ 'isSpeedometerEnabld': true }").is_err());
    }

    #[test]
    fn without_defaults_unlisted_blocks_stay_vanilla() {
        let c = parse("{ blocks: [{ blockIds: ['gravel'], maxSpeed: 30 }] }").unwrap();
        assert_eq!(c.per_block("minecraft:gravel").unwrap().max_speed, Some(30));
        assert!(c.per_block("minecraft:stone").is_none());
    }
}
