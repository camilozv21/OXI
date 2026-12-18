//! Oxi: grabación local (micrófono + audio del sistema),
//! transcripción con varios proveedores, notas con Claude, índice de búsqueda
//! y servidor MCP para usar tus reuniones desde otros agentes.

pub mod audio;
pub mod config;
pub mod controlador;
pub mod deteccion;
pub mod grabar;
pub mod idioma;
pub mod indice;
pub mod mcp;
pub mod notas;
pub mod pipeline;
pub mod registro;
pub mod sistema;
pub mod stt;
