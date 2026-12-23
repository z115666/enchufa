//! Motor de diagnóstico: recibe un `Equipo` y devuelve conclusiones. No toca el sistema.
#![forbid(unsafe_code)]
pub mod cambio;
pub mod evento;
pub mod fecha;
pub mod informe;
pub mod modelo;
pub mod novedades;
pub mod operaciones;
pub mod programas;
pub mod reglas;
pub mod seguridad;
pub mod setupapi;
pub mod textos;
pub mod usb;
pub mod vista;
