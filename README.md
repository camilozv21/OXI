<p align="center"><img src="docs/img/oxi-512.png" width="120" alt="Oxi"></p>

<h1 align="center">Oxi</h1>

<p align="center"><b>Graba, transcribe y resume tus reuniones de Zoom, Teams, Meet o cualquier app.</b><br>
Gratis, de código abierto, hecho en Rust. Sin bots dentro de la llamada y con tus archivos en tu PC.</p>

<p align="center">
  <a href="https://github.com/camilozv21/OXI/releases/latest/download/Oxi.exe"><b>Descargar para Windows</b></a> ·
  <a href="https://camilozv21.github.io/OXI/">Página web</a> ·
  <a href="https://ko-fi.com/camilozv21">Apoyar en Ko-fi</a> ·
  <a href="README.en.md">English</a>
</p>

---

## Empezar

1. Descarga **[Oxi.exe](https://github.com/camilozv21/OXI/releases/latest/download/Oxi.exe)** y ábrelo. No necesita instalador.
   Si Windows SmartScreen muestra un aviso, elige “Más información” y “Ejecutar de todas formas” (el programa aún no está firmado).
2. La primera vez se abre en **Ajustes**: pega una clave de transcripción (ElevenLabs recomendado) y una de Claude, y guarda.
3. Listo. Oxi queda junto al reloj y **graba sola** cuando Zoom o Teams usan el micrófono. También puedes grabar con un clic.

La app está en **español e inglés**: cámbialo con el selector ES / EN del menú lateral o en Ajustes. Las notas se escriben en el idioma que elijas.

Cerrar la ventana no cierra la app. Para salir, clic derecho en el ícono junto al reloj y **Salir**.

> Avisa siempre a los participantes antes de grabar y cumple las leyes de tu país sobre grabación de conversaciones.

## Pantallas

- **Grabar**: botón para empezar/parar, título y contexto opcional, medidores de tu voz y de la llamada, y la actividad reciente.
- **Reuniones**: todas tus reuniones con buscador de texto completo. Cada una tiene pestañas de Notas, Transcripción (con colores por persona y marcas de tiempo) y Archivos. Puedes copiar, escuchar, regenerar notas, volver a transcribir o importar un audio/video que ya tengas.
- **Ajustes**: idioma, claves de API, proveedor de transcripción, modelo de Claude, micrófono y salida de audio, carpeta, grabación automática e inicio con Windows.

## Qué guarda cada reunión

En `reuniones\<fecha> <título>\`:

| Archivo | Contenido |
|---|---|
| `notas.md` | Resumen, temas, decisiones, tareas, preguntas abiertas |
| `transcripcion.md` / `.txt` / `.json` | Transcripción completa con quién habló y cuándo |
| `mic.wav`, `sistema.wav`, `mezcla.wav` | Tu voz, la de los demás y ambas |
| `reunion.json` | Título, fecha, duración, proveedor |

## Proveedores de transcripción

| Proveedor | Precio aprox. | Notas |
|---|---|---|
| ElevenLabs Scribe v3 | US$0,20/h | Recomendado: muy preciso, deduce nombres |
| Soniox v6 | US$0,10/h | El más barato |
| AssemblyAI 3.7 | US$0,23/h | |
| Whisper local | Gratis | Sin internet; necesita whisper.cpp y un modelo |

## Usar tus reuniones en otros lugares (MCP)

`reuniones.exe mcp` es un servidor MCP para que Claude Desktop, Claude Code u otra app consulte tus reuniones (listar, buscar, leer). En Claude Desktop, agrega en la configuración de MCP:

```json
{
  "mcpServers": {
    "reuniones": { "command": "C:\\ruta\\a\\reuniones.exe", "args": ["mcp"] }
  }
}
```

## Línea de comandos (opcional)

`reuniones.exe` hace lo mismo desde PowerShell:

```
.\reuniones.exe grabar --titulo "Cliente X"
.\reuniones.exe procesar C:\videos\reunion.mp4
.\reuniones.exe buscar "presupuesto"
.\reuniones.exe lista
.\reuniones.exe dispositivos
.\reuniones.exe detectar
```

## Compilar desde el código

Necesitas [Rust](https://rustup.rs) 1.85 o superior.

```
git clone https://github.com/camilozv21/OXI
cd OXI
cargo build --release
```

Quedan `target\release\Oxi.exe` (la app) y `target\release\reuniones.exe` (línea de comandos y servidor MCP).

### Estructura

| Carpeta | Qué hay |
|---|---|
| `src/app/` | Interfaz (egui): grabar, reuniones, ajustes, bandeja |
| `src/stt/` | Proveedores de transcripción |
| `src/grabar.rs`, `src/audio.rs` | Captura WASAPI del micrófono y del audio del sistema |
| `src/notas.rs` | Notas con Claude |
| `src/indice.rs`, `src/mcp.rs` | Buscador (SQLite FTS5) y servidor MCP |
| `docs/` | Página web (GitHub Pages) |

## Contribuir

Los issues y pull requests son bienvenidos.

## Apoyar el proyecto

Oxi es gratis. Si te ahorra tiempo, puedes invitarme un café en [Ko-fi](https://ko-fi.com/camilozv21) o dejar una estrella al repositorio.

## Licencia

[MIT](LICENSE)
