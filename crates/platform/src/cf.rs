//! Valores de propiedades con la forma de CoreFoundation (`CFNumber`,
//! `CFBoolean`, `CFArray`, diccionarios con claves de texto).
//!
//! El motor configura el codificador como una bolsa de propiedades (igual que
//! con VideoToolbox); `vt::CompressionSession` las traduce a Media Foundation.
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

/// Cualquier valor (como `CFTypeRef`).
#[derive(Clone, Debug, PartialEq)]
pub struct CFType(pub Value);

impl CFType {
    /// El valor visto como `T` si es de ese tipo.
    pub fn downcast_ref<T: Downcast>(&self) -> Option<&T> {
        T::from_type(self)
    }

    pub fn value(&self) -> &Value {
        &self.0
    }

    pub fn retained(value: Value) -> CFRetained<CFType> {
        CFRetained(Box::new(CFType(value)))
    }
}

/// Tipos a los que se puede convertir un `CFType`.
pub trait Downcast: Sized {
    fn from_type(value: &CFType) -> Option<&Self>;
}

/// Valor retenido (en Windows, simplemente propio).
#[derive(Clone, Debug, PartialEq)]
pub struct CFRetained<T>(Box<T>);

impl<T> Deref for CFRetained<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.0
    }
}

macro_rules! wrapper {
    ($name:ident) => {
        #[derive(Clone, Debug, PartialEq)]
        #[repr(transparent)]
        pub struct $name(CFType);

        impl Deref for $name {
            type Target = CFType;
            fn deref(&self) -> &CFType {
                &self.0
            }
        }

        impl $name {
            fn wrap(value: &CFType) -> &Self {
                // SAFETY: `repr(transparent)` sobre `CFType`: misma representación.
                unsafe { &*(value as *const CFType as *const Self) }
            }
        }
    };
}

wrapper!(CFNumber);
wrapper!(CFBoolean);
wrapper!(CFString);

impl CFNumber {
    pub fn new_i32(v: i32) -> CFRetained<Self> {
        CFRetained(Box::new(Self(CFType(Value::Int(v.into())))))
    }
    pub fn new_i64(v: i64) -> CFRetained<Self> {
        CFRetained(Box::new(Self(CFType(Value::Int(v)))))
    }
    pub fn new_u32(v: u32) -> CFRetained<Self> {
        CFRetained(Box::new(Self(CFType(Value::Int(v.into())))))
    }
    pub fn new_f32(v: f32) -> CFRetained<Self> {
        CFRetained(Box::new(Self(CFType(Value::Float(v.into())))))
    }
    pub fn new_f64(v: f64) -> CFRetained<Self> {
        CFRetained(Box::new(Self(CFType(Value::Float(v)))))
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

impl Downcast for CFNumber {
    fn from_type(value: &CFType) -> Option<&Self> {
        matches!(value.0, Value::Int(_) | Value::Float(_)).then(|| Self::wrap(value))
    }
}

static TRUE: CFBoolean = CFBoolean(CFType(Value::Bool(true)));
static FALSE: CFBoolean = CFBoolean(CFType(Value::Bool(false)));

impl CFBoolean {
    pub fn new(v: bool) -> &'static Self {
        if v { &TRUE } else { &FALSE }
    }
    pub fn as_bool(&self) -> bool {
        matches!(self.0.0, Value::Bool(true))
    }
}

impl Downcast for CFBoolean {
    fn from_type(value: &CFType) -> Option<&Self> {
        matches!(value.0, Value::Bool(_)).then(|| Self::wrap(value))
    }
}

impl CFString {
    /// Constante de texto (claves y valores de las propiedades).
    pub const fn from_static_str(text: &'static str) -> Self {
        Self(CFType(Value::Text(text)))
    }
    pub fn as_str(&self) -> &'static str {
        match self.0.0 {
            Value::Text(t) => t,
            _ => "",
        }
    }
}

impl std::fmt::Display for CFString {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl Downcast for CFString {
    fn from_type(value: &CFType) -> Option<&Self> {
        matches!(value.0, Value::Text(_)).then(|| Self::wrap(value))
    }
}

/// Lista de valores.
#[derive(Clone, Debug, PartialEq)]
#[repr(transparent)]
pub struct CFArray<T = CFType>(CFType, PhantomData<T>);

impl<T> Deref for CFArray<T> {
    type Target = CFType;
    fn deref(&self) -> &CFType {
        &self.0
    }
}

impl CFArray<CFType> {
    pub fn from_objects(items: &[&CFType]) -> CFRetained<Self> {
        let values = items.iter().map(|v| v.0.clone()).collect();
        CFRetained(Box::new(Self(CFType(Value::Array(values)), PhantomData)))
    }
}

/// Diccionario de claves de texto (opciones de la sesión de codificación).
#[derive(Clone, Debug, Default)]
pub struct CFDictionary(Arc<Mutex<HashMap<&'static str, Value>>>);

impl CFDictionary {
    pub fn set(&self, key: &CFString, value: &CFType) {
        self.0.lock().insert(key.as_str(), value.0.clone());
    }
    pub fn get(&self, key: &CFString) -> Option<CFType> {
        self.0.lock().get(key.as_str()).cloned().map(CFType)
    }
    pub fn bool(&self, key: &CFString) -> Option<bool> {
        match self.0.lock().get(key.as_str()) {
            Some(Value::Bool(b)) => Some(*b),
            _ => None,
        }
    }
}

/// Diccionario mutable de claves de texto.
pub type Dict = CFDictionary;

pub fn dict() -> Dict {
    CFDictionary::default()
}

pub fn set_i32(d: &Dict, key: &CFString, value: i32) {
    d.set(key, &CFNumber::new_i32(value));
}

pub fn set_bool(d: &Dict, key: &CFString, value: bool) {
    d.set(key, CFBoolean::new(value));
}

/// El diccionario tal cual (las APIs de este crate lo aceptan directamente).
pub fn as_cfdict(d: &Dict) -> &CFDictionary {
    d
}
