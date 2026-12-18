<p align="center"><img src="docs/img/oxi-512.png" width="120" alt="Oxi"></p>

<h1 align="center">Oxi</h1>

<p align="center"><b>Record, transcribe and summarize your Zoom, Teams, Meet or any other meetings.</b><br>
Free, open source, built in Rust. No bots in the call, and your files stay on your PC.</p>

<p align="center">
  <a href="https://github.com/camilozv21/OXI/releases/latest/download/Oxi.exe"><b>Download for Windows</b></a> ·
  <a href="https://camilozv21.github.io/OXI/?lang=en">Website</a> ·
  <a href="https://ko-fi.com/camilozv21">Support on Ko-fi</a> ·
  <a href="README.es.md">Español</a>
</p>

---

## Getting started

1. Download **[Oxi.exe](https://github.com/camilozv21/OXI/releases/latest/download/Oxi.exe)** and open it. No installer needed.
   If Windows SmartScreen shows a warning, choose “More info” and “Run anyway” (the program isn't signed yet).
2. The first time it opens in **Settings**: paste a transcription key (ElevenLabs recommended) and a Claude key, then save.
3. Done. Oxi sits next to the clock and **records automatically** when Zoom or Teams use the microphone. You can also record with one click.

The app works in **English and Spanish**: switch with the ES / EN toggle in the sidebar or in Settings. The notes are written in the language you pick.

Closing the window doesn't quit the app. To quit, right-click the icon next to the clock and choose **Quit**.

> Always tell participants before recording and follow your country's laws on recording conversations.

## Screens

- **Record**: start/stop button, optional title and context, live levels for your voice and the call, recent activity.
- **Meetings**: all your meetings with full-text search. Each one has Notes, Transcript (colored by speaker, with timestamps) and Files tabs. Copy, listen, regenerate notes, re-transcribe or import audio/video you already have.
- **Settings**: language, API keys, transcription provider, Claude model, microphone and output, folder, automatic recording and start with Windows.

## What each meeting saves

In `reuniones\<date> <title>\`:

| File | Contents |
|---|---|
| `notas.md` | Summary, topics, decisions, tasks, open questions |
| `transcripcion.md` / `.txt` / `.json` | Full transcript with who spoke and when |
| `mic.wav`, `sistema.wav`, `mezcla.wav` | Your voice, everyone else, and both |
| `reunion.json` | Title, date, duration, provider |

## Transcription providers

| Provider | Approx. price | Notes |
|---|---|---|
| ElevenLabs Scribe v3 | US$0.20/h | Recommended: very accurate, infers names |
| Soniox v6 | US$0.10/h | The cheapest |
| AssemblyAI 3.7 | US$0.23/h | |
| Local Whisper | Free | Offline; needs whisper.cpp and a model |

## Use your meetings anywhere (MCP)

`reuniones.exe mcp` is an MCP server so Claude Desktop, Claude Code or other apps can list, search and read your meetings. In Claude Desktop, add to the MCP config:

```json
{
  "mcpServers": {
    "reuniones": { "command": "C:\\path\\to\\reuniones.exe", "args": ["mcp"] }
  }
}
```

## Command line (optional)

`reuniones.exe` does the same from PowerShell:

```
.\reuniones.exe grabar --titulo "Client X"
.\reuniones.exe procesar C:\videos\meeting.mp4
.\reuniones.exe buscar "budget"
.\reuniones.exe lista
.\reuniones.exe dispositivos
.\reuniones.exe detectar
```

## Build from source

You need [Rust](https://rustup.rs) 1.85 or newer.

```
git clone https://github.com/camilozv21/OXI
cd OXI
cargo build --release
```

You get `target\release\Oxi.exe` (the app) and `target\release\reuniones.exe` (command line and MCP server).

### Project layout

| Folder | What's inside |
|---|---|
| `src/app/` | Interface (egui): record, meetings, settings, tray |
| `src/stt/` | Transcription providers |
| `src/grabar.rs`, `src/audio.rs` | WASAPI capture of the microphone and system audio |
| `src/notas.rs` | Notes with Claude |
| `src/indice.rs`, `src/mcp.rs` | Search (SQLite FTS5) and MCP server |
| `docs/` | Website (GitHub Pages) |

## Contributing

Issues and pull requests are welcome.

## Support the project

Oxi is free. If it saves you time, you can buy me a coffee on [Ko-fi](https://ko-fi.com/camilozv21) or star the repository.

## License

[MIT](LICENSE)
