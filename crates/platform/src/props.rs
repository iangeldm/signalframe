//! Valores de propiedades con la forma de CoreFoundation (`PropNumber`,
//! `PropBool`, `PropArray`, diccionarios con claves de texto).
//!
//! El motor configura el codificador como una bolsa de propiedades (igual que
//! con VideoToolbox); `encoder::CompressionSession` las traduce a Media Foundation.
//! Son tipos de Rust puros: no hay nada de CoreFoundation en Windows.

use parking_lot::Mutex;
use std::collections::HashMap;
use std::marker::PhantomData;
use std::ops::Deref;
use std::sync::Arc;

/// Valor guardado.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Int(i64),
    Float(f64),
    Bool(bool),
    Text(&'static str),
    Array(Vec<Value>),
    Dict(HashMap<&'static str, Value>),
}

/// Cualquier valor (como `Prop`).
#[derive(Clone, Debug, PartialEq)]
pub struct Prop(pub Value);

impl Prop {
    /// El valor visto como `T` si es de ese tipo.
    pub fn downcast_ref<T: Downcast>(&self) -> Option<&T> {
        T::from_type(self)
    }

    pub fn value(&self) -> &Value {
        &self.0
    }

    pub fn retained(value: Value) -> Retained<Prop> {
        Retained(Box::new(Prop(value)))
    }
}

/// Tipos a los que se puede convertir un `Prop`.
pub trait Downcast: Sized {
    fn from_type(value: &Prop) -> Option<&Self>;
}

/// Valor retenido (en Windows, simplemente propio).
#[derive(Clone, Debug, PartialEq)]
pub struct Retained<T>(Box<T>);

impl<T> Deref for Retained<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.0
    }
}

macro_rules! wrapper {
    ($name:ident) => {
        #[derive(Clone, Debug, PartialEq)]
        #[repr(transparent)]
        pub struct $name(Prop);

        impl Deref for $name {
            type Target = Prop;
            fn deref(&self) -> &Prop {
                &self.0
            }
        }

        impl $name {
            fn wrap(value: &Prop) -> &Self {
                // SAFETY: `repr(transparent)` sobre `Prop`: misma representación.
                unsafe { &*(value as *const Prop as *const Self) }
            }
        }
    };
}

wrapper!(PropNumber);
wrapper!(PropBool);
wrapper!(PropKey);

impl PropNumber {
    pub fn new_i32(v: i32) -> Retained<Self> {
        Retained(Box::new(Self(Prop(Value::Int(v.into())))))
    }
    pub fn new_i64(v: i64) -> Retained<Self> {
        Retained(Box::new(Self(Prop(Value::Int(v)))))
    }
    pub fn new_u32(v: u32) -> Retained<Self> {
        Retained(Box::new(Self(Prop(Value::Int(v.into())))))
    }
    pub fn new_f32(v: f32) -> Retained<Self> {
        Retained(Box::new(Self(Prop(Value::Float(v.into())))))
    }
    pub fn new_f64(v: f64) -> Retained<Self> {
        Retained(Box::new(Self(Prop(Value::Float(v)))))
    }
    pub fn as_i64(&self) -> Option<i64> {
        match self.0.0 {
            Value::Int(v) => Some(v),
            Value::Float(v) => Some(v as i64),
            _ => None,
        }
    }
    pub fn as_f64(&self) -> Option<f64> {
        match self.0.0 {
            Value::Int(v) => Some(v as f64),
            Value::Float(v) => Some(v),
            _ => None,
        }
    }
}

impl Downcast for PropNumber {
    fn from_type(value: &Prop) -> Option<&Self> {
        matches!(value.0, Value::Int(_) | Value::Float(_)).then(|| Self::wrap(value))
    }
}

static TRUE: PropBool = PropBool(Prop(Value::Bool(true)));
static FALSE: PropBool = PropBool(Prop(Value::Bool(false)));

impl PropBool {
    pub fn new(v: bool) -> &'static Self {
        if v { &TRUE } else { &FALSE }
    }
    pub fn as_bool(&self) -> bool {
        matches!(self.0.0, Value::Bool(true))
    }
}

impl Downcast for PropBool {
    fn from_type(value: &Prop) -> Option<&Self> {
        matches!(value.0, Value::Bool(_)).then(|| Self::wrap(value))
    }
}

impl PropKey {
    /// Constante de texto (claves y valores de las propiedades).
    pub const fn from_static_str(text: &'static str) -> Self {
        Self(Prop(Value::Text(text)))
    }
    pub fn as_str(&self) -> &'static str {
        match self.0.0 {
            Value::Text(t) => t,
            _ => "",
        }
    }
}

impl std::fmt::Display for PropKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl Downcast for PropKey {
    fn from_type(value: &Prop) -> Option<&Self> {
        matches!(value.0, Value::Text(_)).then(|| Self::wrap(value))
    }
}

/// Lista de valores.
#[derive(Clone, Debug, PartialEq)]
#[repr(transparent)]
pub struct PropArray<T = Prop>(Prop, PhantomData<T>);

impl<T> Deref for PropArray<T> {
    type Target = Prop;
    fn deref(&self) -> &Prop {
        &self.0
    }
}

impl PropArray<Prop> {
    pub fn from_objects(items: &[&Prop]) -> Retained<Self> {
        let values = items.iter().map(|v| v.0.clone()).collect();
        Retained(Box::new(Self(Prop(Value::Array(values)), PhantomData)))
    }
}

/// Diccionario de claves de texto (opciones de la sesión de codificación).
#[derive(Clone, Debug, Default)]
pub struct PropDict(Arc<Mutex<HashMap<&'static str, Value>>>);

impl PropDict {
    pub fn set(&self, key: &PropKey, value: &Prop) {
        self.0.lock().insert(key.as_str(), value.0.clone());
    }
    pub fn get(&self, key: &PropKey) -> Option<Prop> {
        self.0.lock().get(key.as_str()).cloned().map(Prop)
    }
    pub fn bool(&self, key: &PropKey) -> Option<bool> {
        match self.0.lock().get(key.as_str()) {
            Some(Value::Bool(b)) => Some(*b),
            _ => None,
        }
    }
}

/// Diccionario mutable de claves de texto.
pub type Dict = PropDict;

pub fn dict() -> Dict {
    PropDict::default()
}

pub fn set_i32(d: &Dict, key: &PropKey, value: i32) {
    d.set(key, &PropNumber::new_i32(value));
}

pub fn set_bool(d: &Dict, key: &PropKey, value: bool) {
    d.set(key, PropBool::new(value));
}

/// El diccionario tal cual (las APIs de este crate lo aceptan directamente).
pub fn as_prop_dict(d: &Dict) -> &PropDict {
    d
}
