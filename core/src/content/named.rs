//! Content's JSON read into its types, with a struct that has named fields taken from an object alone. serde's
//! derived structs also take a list, for their fields in declared order, which `deny_unknown_fields` does not
//! stop: `"toughness": [80, 4]` would be a threshold and a durability nobody named.
//!
//! It is done around the deserializer, and not at the types, so that a type added later is held to it without a
//! word of its own. What serde buffers before it reads it (`flatten`, `untagged`, an internally or adjacently
//! tagged enum, a `Value`) is read past this, so no content type may be read that way.

use std::fmt;

use serde::de::{
    DeserializeOwned, DeserializeSeed, Deserializer, EnumAccess, Error, MapAccess, SeqAccess, VariantAccess, Visitor,
};

use super::Content;

/// Parses `text` as the file `T`. A list found for named fields is refused by the path to it, from the file's name.
pub(super) fn read<T: Content>(text: &str) -> serde_json::Result<T> {
    read_from(text, T::FILE.strip_suffix(".json").unwrap_or(T::FILE))
}

/// `read`, of any type, its paths starting at `root`.
fn read_from<T: DeserializeOwned>(text: &str, root: &str) -> serde_json::Result<T> {
    let root = Path::Root(root);
    let mut json = serde_json::Deserializer::from_str(text);
    let value = T::deserialize(Wrap { inner: &mut json, at: At::Value(&root) })?;
    json.end()?;
    Ok(value)
}

/// Where in a file a value is.
#[derive(Clone, Copy)]
enum Path<'a> {
    Root(&'a str),
    Key(&'a Path<'a>, &'a str),
    Index(&'a Path<'a>, usize),
}

impl fmt::Display for Path<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Root(file) => f.write_str(file),
            Self::Key(of, key) => write!(f, "{of}.{key}"),
            Self::Index(of, index) => write!(f, "{of}[{index}]"),
        }
    }
}

/// What is being read: a value, or a key or variant's name, which is kept for the paths below it.
enum At<'a> {
    Value(&'a Path<'a>),
    Key(&'a mut String),
}

/// A deserializer, visitor or seed of serde's, handing everything through and wrapping what it hands on, so that
/// every depth is read through this.
struct Wrap<'a, X> {
    inner: X,
    at: At<'a>,
}

/// The visitor of a struct with named fields, or of a variant with them: it takes an object alone.
struct Named<'a, V> {
    inner: V,
    path: &'a Path<'a>,
}

impl<'de, V: Visitor<'de>> Visitor<'de> for Named<'_, V> {
    type Value = V::Value;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.inner.expecting(f)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, _: A) -> Result<V::Value, A::Error> {
        Err(A::Error::custom(format_args!("{}: expected named fields, found a list", self.path)))
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<V::Value, A::Error> {
        self.inner.visit_map(Fields { inner: map, path: self.path, key: String::new() })
    }
}

macro_rules! hand_on {
    ($($method:ident($($argument:ident: $type:ty),*))+) => {$(
        fn $method<V: Visitor<'de>>(self, $($argument: $type,)* visitor: V) -> Result<V::Value, D::Error> {
            self.inner.$method($($argument,)* Wrap { inner: visitor, at: self.at })
        }
    )+};
}

impl<'de, D: Deserializer<'de>> Deserializer<'de> for Wrap<'_, D> {
    type Error = D::Error;

    hand_on! {
        deserialize_any() deserialize_bool() deserialize_i8() deserialize_i16() deserialize_i32() deserialize_i64()
        deserialize_i128() deserialize_u8() deserialize_u16() deserialize_u32() deserialize_u64() deserialize_u128()
        deserialize_f32() deserialize_f64() deserialize_char() deserialize_str() deserialize_string()
        deserialize_bytes() deserialize_byte_buf() deserialize_option() deserialize_unit() deserialize_seq()
        deserialize_map() deserialize_identifier() deserialize_ignored_any()
        deserialize_unit_struct(name: &'static str)
        deserialize_newtype_struct(name: &'static str)
        deserialize_tuple(len: usize)
        deserialize_tuple_struct(name: &'static str, len: usize)
        deserialize_enum(name: &'static str, variants: &'static [&'static str])
    }

    fn deserialize_struct<V: Visitor<'de>>(
        self,
        name: &'static str,
        fields: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, D::Error> {
        match self.at {
            At::Value(path) => self.inner.deserialize_struct(name, fields, Named { inner: visitor, path }),
            At::Key(_) => self.inner.deserialize_struct(name, fields, visitor),
        }
    }

    fn is_human_readable(&self) -> bool {
        self.inner.is_human_readable()
    }
}

macro_rules! hand_back {
    ($($method:ident($type:ty))+) => {$(
        fn $method<E: Error>(self, value: $type) -> Result<V::Value, E> {
            self.inner.$method(value)
        }
    )+};
}

impl<'de, V: Visitor<'de>> Visitor<'de> for Wrap<'_, V> {
    type Value = V::Value;

    hand_back! {
        visit_bool(bool) visit_i64(i64) visit_i128(i128) visit_u64(u64) visit_u128(u128) visit_f64(f64)
        visit_bytes(&[u8]) visit_borrowed_bytes(&'de [u8])
    }

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.inner.expecting(f)
    }

    fn visit_str<E: Error>(mut self, value: &str) -> Result<V::Value, E> {
        self.keep(value);
        self.inner.visit_str(value)
    }

    fn visit_borrowed_str<E: Error>(mut self, value: &'de str) -> Result<V::Value, E> {
        self.keep(value);
        self.inner.visit_borrowed_str(value)
    }

    fn visit_unit<E: Error>(self) -> Result<V::Value, E> {
        self.inner.visit_unit()
    }

    fn visit_none<E: Error>(self) -> Result<V::Value, E> {
        self.inner.visit_none()
    }

    fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<V::Value, D::Error> {
        self.inner.visit_some(Wrap { inner: deserializer, at: self.at })
    }

    fn visit_newtype_struct<D: Deserializer<'de>>(self, deserializer: D) -> Result<V::Value, D::Error> {
        self.inner.visit_newtype_struct(Wrap { inner: deserializer, at: self.at })
    }

    fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<V::Value, A::Error> {
        match self.at {
            At::Value(path) => self.inner.visit_seq(Items { inner: seq, path, index: 0 }),
            At::Key(_) => self.inner.visit_seq(seq),
        }
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<V::Value, A::Error> {
        match self.at {
            At::Value(path) => self.inner.visit_map(Fields { inner: map, path, key: String::new() }),
            At::Key(_) => self.inner.visit_map(map),
        }
    }

    fn visit_enum<A: EnumAccess<'de>>(self, data: A) -> Result<V::Value, A::Error> {
        match self.at {
            At::Value(path) => self.inner.visit_enum(Variants { inner: data, path }),
            At::Key(_) => self.inner.visit_enum(data),
        }
    }
}

impl<V> Wrap<'_, V> {
    /// Keeps `value` when it is a key or a variant's name.
    fn keep(&mut self, value: &str) {
        if let At::Key(key) = &mut self.at {
            key.clear();
            key.push_str(value);
        }
    }
}

impl<'de, S: DeserializeSeed<'de>> DeserializeSeed<'de> for Wrap<'_, S> {
    type Value = S::Value;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<S::Value, D::Error> {
        self.inner.deserialize(Wrap { inner: deserializer, at: self.at })
    }
}

/// The items of a list at `path`.
struct Items<'a, A> {
    inner: A,
    path: &'a Path<'a>,
    index: usize,
}

impl<'de, A: SeqAccess<'de>> SeqAccess<'de> for Items<'_, A> {
    type Error = A::Error;

    fn next_element_seed<S: DeserializeSeed<'de>>(&mut self, seed: S) -> Result<Option<S::Value>, A::Error> {
        let path = Path::Index(self.path, self.index);
        self.index += 1;
        self.inner.next_element_seed(Wrap { inner: seed, at: At::Value(&path) })
    }

    fn size_hint(&self) -> Option<usize> {
        self.inner.size_hint()
    }
}

/// The entries of an object at `path`, `key` the one being read.
struct Fields<'a, A> {
    inner: A,
    path: &'a Path<'a>,
    key: String,
}

impl<'de, A: MapAccess<'de>> MapAccess<'de> for Fields<'_, A> {
    type Error = A::Error;

    fn next_key_seed<S: DeserializeSeed<'de>>(&mut self, seed: S) -> Result<Option<S::Value>, A::Error> {
        self.inner.next_key_seed(Wrap { inner: seed, at: At::Key(&mut self.key) })
    }

    fn next_value_seed<S: DeserializeSeed<'de>>(&mut self, seed: S) -> Result<S::Value, A::Error> {
        let path = Path::Key(self.path, &self.key);
        self.inner.next_value_seed(Wrap { inner: seed, at: At::Value(&path) })
    }

    fn size_hint(&self) -> Option<usize> {
        self.inner.size_hint()
    }
}

/// The variants of an enum at `path`.
struct Variants<'a, A> {
    inner: A,
    path: &'a Path<'a>,
}

impl<'a, 'de, A: EnumAccess<'de>> EnumAccess<'de> for Variants<'a, A> {
    type Error = A::Error;
    type Variant = Variant<'a, A::Variant>;

    fn variant_seed<S: DeserializeSeed<'de>>(self, seed: S) -> Result<(S::Value, Self::Variant), A::Error> {
        let mut name = String::new();
        let (value, variant) = self.inner.variant_seed(Wrap { inner: seed, at: At::Key(&mut name) })?;
        Ok((value, Variant { inner: variant, path: self.path, name }))
    }
}

/// What the variant `name` of an enum at `path` holds.
struct Variant<'a, A> {
    inner: A,
    path: &'a Path<'a>,
    name: String,
}

impl<'de, A: VariantAccess<'de>> VariantAccess<'de> for Variant<'_, A> {
    type Error = A::Error;

    fn unit_variant(self) -> Result<(), A::Error> {
        self.inner.unit_variant()
    }

    fn newtype_variant_seed<S: DeserializeSeed<'de>>(self, seed: S) -> Result<S::Value, A::Error> {
        let path = Path::Key(self.path, &self.name);
        self.inner.newtype_variant_seed(Wrap { inner: seed, at: At::Value(&path) })
    }

    fn tuple_variant<V: Visitor<'de>>(self, len: usize, visitor: V) -> Result<V::Value, A::Error> {
        let path = Path::Key(self.path, &self.name);
        self.inner.tuple_variant(len, Wrap { inner: visitor, at: At::Value(&path) })
    }

    fn struct_variant<V: Visitor<'de>>(
        self,
        fields: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, A::Error> {
        let path = Path::Key(self.path, &self.name);
        self.inner.struct_variant(fields, Named { inner: visitor, path: &path })
    }
}

#[cfg(test)]
mod tests;
