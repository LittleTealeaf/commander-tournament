use core::hash::BuildHasher;
use core::num::ParseIntError;
use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum DeserializableMap<T> {
    Integer(BTreeMap<u32, T>),
    String(BTreeMap<String, T>),
}

impl<T> DeserializableMap<T>
where
    T: for<'a> Deserialize<'a>,
{
    pub fn deserialize_to_map<'de, D>(deserializer: D) -> Result<BTreeMap<u32, T>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let variant = Self::deserialize(deserializer)?;
        variant.try_into().map_err(serde::de::Error::custom)
    }
}

impl<T> TryFrom<DeserializableMap<T>> for BTreeMap<u32, T> {
    type Error = ParseIntError;
    fn try_from(value: DeserializableMap<T>) -> Result<Self, Self::Error> {
        match value {
            DeserializableMap::<T>::Integer(map) => Ok(map),
            DeserializableMap::<T>::String(map) => map
                .into_iter()
                .map(|(key, val)| key.parse().map(|id| (id, val)))
                .collect(),
        }
    }
}

/// For use with serde's `serialize_with` attribute
pub fn ordered_map<S, K, V, HS>(value: &HashMap<K, V, HS>, serializer: S) -> Result<S::Ok, S::Error>
where
    S: Serializer,
    HS: BuildHasher,
    V: Serialize,
    K: Ord + Serialize,
{
    let ordered: BTreeMap<_, _> = value.iter().collect();
    ordered.serialize(serializer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Deserialize, PartialEq)]
    struct Wrapper {
        #[serde(deserialize_with = "DeserializableMap::deserialize_to_map")]
        entries: BTreeMap<u32, String>,
    }

    #[derive(Debug, Serialize)]
    struct OrderedWrapper {
        #[serde(serialize_with = "ordered_map")]
        entries: HashMap<u32, &'static str>,
    }

    #[test]
    fn deserializable_map_parses_integer_and_string_keys() {
        let parsed: Wrapper = serde_json::from_str(r#"{"entries":{"2":"two","1":"one"}}"#).unwrap();
        assert_eq!(
            parsed.entries,
            BTreeMap::from([(1, String::from("one")), (2, String::from("two"))]),
            "string-keyed JSON map should parse to u32 keys"
        );

        let direct = DeserializableMap::Integer(BTreeMap::from([(10, "ten")]));
        let converted: BTreeMap<u32, &str> = direct.try_into().unwrap();
        assert_eq!(
            converted,
            BTreeMap::from([(10, "ten")]),
            "integer variant should pass through directly"
        );

        let err = serde_json::from_str::<Wrapper>(r#"{"entries":{"not_a_number":"bad"}}"#);
        assert!(err.is_err(), "non-numeric string key should fail deserialization");
    }

    #[test]
    fn ordered_map_serializes_keys_in_sorted_order() {
        let mut map = HashMap::new();
        map.insert(3, "c");
        map.insert(1, "a");
        map.insert(2, "b");

        let json = serde_json::to_string(&OrderedWrapper { entries: map }).unwrap();
        assert_eq!(
            json, r#"{"entries":{"1":"a","2":"b","3":"c"}}"#,
            "ordered_map should emit keys in ascending order"
        );
    }
}
