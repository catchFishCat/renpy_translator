# Renpy Translator

A cross-platform desktop application for translating Ren'Py visual novel scripts with AI assistance.

## Features

- **Multi-language Support**: Translate between English, Chinese, and Japanese
- **AI-Powered Analysis**: Get word/phrase analysis to understand context better
- **Reference Translations**: Compare translations from multiple AI models
- **Glossary Management**: Import and manage custom terminology
- **Smart Caching**: Translations are cached for faster subsequent loads
- **Modern UI**: Clean, dark/light theme support with adjustable panels

## Screenshots

> TODO: Add screenshots

## Tech Stack

- **Frontend**: React + TypeScript + Vite
- **Backend**: Rust + Tauri
- **Database**: SQLite (embedded)
- **AI**: OpenAI-compatible API

## Installation

### Download

Download the latest release from [Releases](https://github.com/catchFishCat/renpy_translator/releases).

### Build from Source

Prerequisites:
- Node.js 18+
- Rust 1.70+
- pnpm/npm/yarn

```bash
# Clone the repository
git clone https://github.com/catchFishCat/renpy_translator.git
cd renpy_translator

# Install dependencies
npm install

# Development mode
npm run dev:tauri

# Build for production
npm run tauri build
```

## Usage

1. **Import File**: Click "导入文件" to select a `.rpy` file
2. **Configure API**: Set up your AI model API keys in Settings
3. **Select Languages**: Choose source and target languages
4. **Translate**: Navigate through sentences and translate
5. **Export**: Save the translated file

## Configuration

### API Settings

The app supports any OpenAI-compatible API. Configure in Settings:

- **Analysis Model**: For word/phrase analysis
- **Reference Models**: For translation suggestions (can add multiple)

### Language Support

| Code | Language |
|------|----------|
| `english` | English |
| `chinese` | 中文 (Simplified Chinese) |
| `japanese` | 日文 |

## Development

### Project Structure

```
renpy_translator/
├── src/                 # React frontend
│   ├── App.tsx         # Main component
│   ├── lib/            # API client & types
│   └── styles.css      # Styling
├── src-tauri/          # Rust backend
│   ├── src/
│   │   ├── main.rs     # Entry point
│   │   ├── commands/   # Tauri commands
│   │   ├── llm.rs      # AI integration
│   │   ├── db.rs       # Database layer
│   │   ├── parser.rs   # RPY parser
│   │   └── models.rs   # Data models
│   └── Cargo.toml
└── package.json
```

### Key Files

- `src-tauri/src/parser.rs` - Ren'Py script parser
- `src-tauri/src/llm.rs` - AI translation logic
- `src/App.tsx` - Main UI component

## Roadmap

- [ ] More language support (Korean, German, etc.)
- [ ] Batch translation mode
- [ ] Translation memory (TM) support
- [ ] Plugin system for custom parsers
- [ ] Cloud sync for settings/glossary

## Contributing

Contributions are welcome! Please feel free to submit a Pull Request.

1. Fork the repository
2. Create your feature branch (`git checkout -b feature/amazing-feature`)
3. Commit your changes (`git commit -m 'Add amazing feature'`)
4. Push to the branch (`git push origin feature/amazing-feature`)
5. Open a Pull Request

## License

This project is licensed under the MIT License - see the [LICENSE](LICENSE) file for details.

## Acknowledgments

- Built with [Tauri](https://tauri.app/)
- UI inspired by modern translation tools
- Thanks to all contributors

## Support

- **Issues**: [GitHub Issues](https://github.com/catchFishCat/renpy_translator/issues)
- **Discussions**: [GitHub Discussions](https://github.com/catchFishCat/renpy_translator/discussions)

---

Made with ❤️ by the Renpy Translator community
