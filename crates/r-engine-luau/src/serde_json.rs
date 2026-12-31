// SPDX-License-Identifier: GPL-2.0-or-later
//! Only JSON lives here. Engine policy (e.g. HttpService coercions) stays at the caller.
use crate::{Error, Lua, Result, Table, Value, ffi::*};
use ::serde_json::Value as Json;

impl Lua {
    /// Preserves nulls and the distinction between empty arrays and objects.
    pub fn from_json(&self, json: &Json) -> Result<Value> {
        self.encode_json(json, true, 0)
    }
    /// Plain script data uses nil for null and no metatable for arrays.
    pub fn from_json_plain(&self, json: &Json) -> Result<Value> {
        self.encode_json(json, false, 0)
    }
    fn encode_json(&self, json: &Json, marked: bool, depth: usize) -> Result<Value> {
        if depth > 128 {
            return Err(Error::message("JSON depth limit"));
        }
        Ok(match json {
            Json::Null if marked => Value::LightUserData(std::ptr::null_mut()),
            Json::Null => Value::Nil,
            Json::Bool(v) => Value::Boolean(*v),
            Json::Number(v) => Value::Number(v.as_f64().ok_or_else(|| Error::message("invalid JSON number"))?),
            Json::String(v) => Value::String(self.create_string(v)?),
            Json::Array(values) => {
                let t = self.create_table_with_capacity(values.len(), 0)?;
                if marked {
                    if self.0.array.get().is_none() {
                        let mt = self.create_table()?;
                        mt.set_field("__metatable", Value::Boolean(false))?;
                        mt.set_readonly(true)?;
                        let _ = self.0.array.set(mt);
                    }
                    t.set_metatable(self.0.array.get())?;
                }
                for (i, v) in values.iter().enumerate() {
                    t.raw_set(&Value::Number((i + 1) as f64), &self.encode_json(v, marked, depth + 1)?)?;
                }
                Value::Table(t)
            }
            Json::Object(values) => {
                let t = self.create_table_with_capacity(0, values.len())?;
                for (k, v) in values {
                    t.raw_set(&Value::String(self.create_string(k)?), &self.encode_json(v, marked, depth + 1)?)?;
                }
                Value::Table(t)
            }
        })
    }
    pub fn to_json(&self, value: &Value) -> Result<Json> {
        self.decode_json(value, &mut Vec::new())
    }
    fn decode_json(&self, value: &Value, path: &mut Vec<*const std::ffi::c_void>) -> Result<Json> {
        if path.len() > 128 {
            return Err(Error::message("JSON depth limit"));
        }
        let frame = self.frame(1)?;
        self.push(frame.0, value)?;
        Ok(match value {
            Value::Nil => Json::Null,
            Value::LightUserData(p) if p.is_null() => Json::Null,
            Value::Opaque(_)
                if unsafe { lua_type(frame.0, -1) == LUA_TLIGHTUSERDATA && lua_touserdata(frame.0, -1).is_null() } =>
            {
                Json::Null
            }
            Value::Boolean(b) => Json::Bool(*b),
            Value::Number(n) if n.fract() == 0.0 && n.abs() <= 9007199254740991.0 => Json::from(*n as i64),
            Value::Number(n) if n.is_finite() => Json::from(*n),
            Value::String(s) => Json::String(s.to_str()?),
            Value::Table(t) => {
                drop(frame);
                let ptr = t.pointer()?;
                if path.contains(&ptr) {
                    return Err(Error::message("recursive JSON table"));
                }
                path.push(ptr);
                let result = self.decode_table(t, path)?;
                path.pop();
                result
            }
            _ => return Err(Error::message("unsupported JSON value")),
        })
    }
    fn decode_table(&self, t: &Table, path: &mut Vec<*const std::ffi::c_void>) -> Result<Json> {
        let entries = t.pairs()?;
        let marked = match (t.metatable()?, self.0.array.get()) {
            (Some(mt), Some(marker)) => mt.pointer()? == marker.pointer()?,
            _ => false,
        };
        if marked || entries.iter().any(|(k, _)| matches!(k, Value::Number(_))) {
            let mut array = vec![Json::Null; entries.len()];
            for (key, v) in entries {
                let n = key.as_number()?;
                if n.fract() != 0.0 || n < 1.0 || n > array.len() as f64 {
                    return Err(Error::message("sparse JSON array"));
                }
                array[n as usize - 1] = self.decode_json(&v, path)?;
            }
            Ok(Json::Array(array))
        } else {
            let mut map = ::serde_json::Map::new();
            for (key, v) in entries {
                map.insert(key.to_str()?, self.decode_json(&v, path)?);
            }
            Ok(Json::Object(map))
        }
    }
}
