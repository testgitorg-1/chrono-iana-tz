//! `Serialize`/`Deserialize` for [`Tz`] as its IANA name (feature `serde`).

use std::fmt;

use ::serde::{Deserialize, Deserializer, Serialize, Serializer, de};

use crate::Tz;

impl Serialize for Tz {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.name())
    }
}

impl<'de> Deserialize<'de> for Tz {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Tz, D::Error> {
        struct Visitor;
        impl de::Visitor<'_> for Visitor {
            type Value = Tz;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an IANA timezone string")
            }
            fn visit_str<E: de::Error>(self, value: &str) -> Result<Tz, E> {
                value
                    .parse::<Tz>()
                    .map_err(|_| E::custom(format_args!("failed to parse timezone: '{value}'")))
            }
        }
        deserializer.deserialize_str(Visitor)
    }
}
