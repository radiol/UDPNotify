# UDPNotify - LAN Chat Application

A multicast-based notification system for LAN communication using Rust and egui.

## Features

- **Multicast Communication**: UDP multicast on 224.0.0.100:8080
- **Message ID Deduplication**: Automatic duplicate message detection using UUID
- **Burst Transmission**: 3x burst sending for improved reliability  
- **Popup Notifications**: Semi-transparent popups for incoming messages in top-right corner
- **Auto-dismiss Notifications**: Popups automatically disappear after 10 seconds
- **Manual Dismiss**: Close notifications instantly with the X button
- **Notification Management**: Maximum 5 simultaneous popups with smart overflow handling
- **Multiline Input**: Support for multi-line messages with Ctrl+Enter to send
- **Responsive GUI**: Clean interface that adapts to window size with resizable areas
- **Dynamic Layout**: Message history and input areas scale with window size
- **Japanese Font Support**: UDEV Gothic font embedded for proper Japanese display
- **Real-time Updates**: Live message history with local timestamps (up to 100 messages)
- **Cross-platform**: Works on macOS, Linux, and Windows

## Requirements

- Rust 1.70+
- Network access for UDP multicast (224.0.0.100:8080)

## Installation & Usage

```bash
# Clone and build
git clone <repository-url>
cd UDPNotify
cargo build --release

# Run the application
cargo run

# Or run the release build
./target/release/UDPNotify
```

### Usage Instructions

1. **Type Messages**: Use the multiline text area to compose messages
2. **Send Messages**: Press **Ctrl+Enter** to send, or click the Send button  
3. **New Lines**: Press **Enter** to add line breaks within messages
4. **Resize Window**: Drag window edges to resize - message areas adapt automatically
5. **View History**: Message history shows all sent and received messages with local timestamps
6. **Popup Notifications**: Incoming messages appear as semi-transparent popups in the top-right corner
7. **Close Popups**: Click the **✕** button to dismiss notifications immediately, or wait 10 seconds for auto-dismiss
8. **Japanese Support**: Type Japanese text normally - UDEV Gothic font handles display

## Architecture

- `src/main.rs` - Main application with GUI, font setup, and popup integration
- `src/message.rs` - Message structure with UUID generation and JSON serialization
- `src/network.rs` - Multicast sender/receiver with duplicate detection
- `src/popup.rs` - Popup notification system with expiry management
- `assets/fonts/` - UDEV Gothic font files for Japanese support
- `tests/ui_integration_test.rs` - Integration tests for popup functionality

## Font License

This application includes UDEV Gothic font (SIL Open Font License 1.1).
See [FONT_LICENSES.md](FONT_LICENSES.md) for complete license information.

## Development

Built using BDD (Behavior-Driven Development) and TDD (Test-Driven Development) methodology.

```bash
# Run tests
cargo test

# Run with debug output
cargo run --bin debug

# Build release version
cargo build --release
```

## Network Configuration

- **Multicast Address**: 224.0.0.100
- **Port**: 8080
- **Protocol**: UDP
- **Scope**: LAN only (TTL=1)

## Message Format

```json
{
  "id": "550e8400-e29b-41d4-a716-446655440000",
  "sender": "hostname",
  "timestamp": "2025-01-26T10:30:00Z",
  "content": "Hello everyone!",
  "message_type": "notification"
}
```

## License

This project is open source. Font license information is available in [FONT_LICENSES.md](FONT_LICENSES.md).