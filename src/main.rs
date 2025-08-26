mod message;
mod network;
mod popup;

use eframe::egui;
use message::Message;
use network::{MulticastReceiver, MulticastSender};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;

#[derive(Default)]
struct UDPNotifyApp {
    input: String,
    messages: Arc<Mutex<VecDeque<Message>>>,
    _sender: Option<Arc<MulticastSender>>,
    message_tx: Option<mpsc::UnboundedSender<String>>,
}

impl UDPNotifyApp {
    fn new() -> Self {
        let messages = Arc::new(Mutex::new(VecDeque::with_capacity(100)));
        let (message_tx, mut message_rx) = mpsc::unbounded_channel::<String>();
        let messages_clone = Arc::clone(&messages);

        // Start network components in background
        std::thread::spawn(move || {
            let rt = tokio::runtime::Runtime::new().unwrap();
            rt.block_on(async {
                if let Ok(sender) = MulticastSender::new().await
                    && let Ok(mut receiver) = MulticastReceiver::new().await
                {
                    let sender = Arc::new(sender);
                    let hostname = gethostname::gethostname().to_string_lossy().to_string();

                    // Spawn receiver task
                    let messages_for_receiver = Arc::clone(&messages_clone);
                    let hostname_clone = hostname.clone();
                    tokio::spawn(async move {
                        loop {
                            if let Ok(Some(msg)) = receiver.receive_message().await {
                                // Don't show our own messages and filter out invalid messages
                                if msg.sender != hostname_clone && !msg.content.trim().is_empty() {
                                    let mut msgs = messages_for_receiver.lock().unwrap();
                                    if msgs.len() >= 100 {
                                        msgs.pop_back();
                                    }
                                    msgs.push_front(msg);
                                }
                            }
                            tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;
                        }
                    });

                    // Handle outgoing messages
                    while let Some(content) = message_rx.recv().await {
                        let msg = Message::new(hostname.clone(), content);

                        // Add to our own history
                        {
                            let mut msgs = messages_clone.lock().unwrap();
                            if msgs.len() >= 100 {
                                msgs.pop_back();
                            }
                            msgs.push_front(msg.clone());
                        }

                        // Send with burst for reliability
                        if let Err(e) = sender.send_burst(&msg, 3).await {
                            eprintln!("Failed to send message: {}", e);
                        }
                    }
                }
            });
        });

        Self {
            input: String::new(),
            messages,
            _sender: None,
            message_tx: Some(message_tx),
        }
    }
}

impl eframe::App for UDPNotifyApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("UDPNotify - LAN Chat");
            ui.separator();

            // Message input area - fixed height for consistency
            ui.vertical(|ui| {
                ui.label("Message (Ctrl+Enter to send):");

                // Calculate dynamic height for input area based on window size
                let window_height = ui.ctx().screen_rect().height();
                let input_height = (window_height * 0.15).clamp(60.0, 120.0); // 15% of window height, between 60-120px

                let response = ui.add_sized(
                    [ui.available_width(), input_height],
                    egui::TextEdit::multiline(&mut self.input)
                        .hint_text("Type your message here..."),
                );

                ui.horizontal(|ui| {
                    if ui.button("Send").clicked() && !self.input.trim().is_empty() {
                        if let Some(tx) = &self.message_tx {
                            let _ = tx.send(self.input.clone());
                        }
                        self.input.clear();
                    }

                    ui.label("Press Ctrl+Enter to send, Enter for new line");
                });

                // Handle Ctrl+Enter for sending
                if response.has_focus()
                    && ui.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Enter))
                    && !self.input.trim().is_empty()
                {
                    if let Some(tx) = &self.message_tx {
                        let _ = tx.send(self.input.clone());
                    }
                    self.input.clear();
                }
            });

            ui.separator();

            // Message history
            ui.label("Message History:");

            // Calculate available height for message history
            let available_height = ui.available_height();
            let history_height = (available_height - 20.0).max(100.0); // Reserve some space and ensure minimum height

            egui::ScrollArea::vertical()
                .max_height(history_height)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let messages = self.messages.lock().unwrap();
                    for message in messages.iter() {
                        ui.group(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(format!(
                                    "[{}]",
                                    message.local_timestamp().format("%H:%M:%S")
                                ));
                                ui.strong(&message.sender);
                            });

                            // Display message content with proper line breaks
                            ui.add_space(4.0);
                            ui.label(&message.content);
                        });
                        ui.add_space(4.0);
                    }

                    if messages.is_empty() {
                        ui.centered_and_justified(|ui| {
                            ui.label(
                                "No messages yet...\nStart typing and press Ctrl+Enter to send!",
                            );
                        });
                    }
                });
        });

        // Request repaint to keep UI responsive
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
}

fn main() -> Result<(), eframe::Error> {
    let args: Vec<String> = std::env::args().collect();

    if args.len() > 1 && args[1] == "--cli" {
        return run_cli_mode();
    }

    println!("UDPNotify starting...");

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([700.0, 600.0]) // Larger default size
            .with_min_inner_size([500.0, 400.0]) // Larger minimum size
            .with_title("UDPNotify - LAN Chat")
            .with_resizable(true),
        ..Default::default()
    };

    eframe::run_native(
        "UDPNotify",
        options,
        Box::new(|cc| {
            setup_fonts(&cc.egui_ctx);
            Ok(Box::new(UDPNotifyApp::new()))
        }),
    )
}

fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    // Load UDEV Gothic font for Japanese text support
    let font_data = include_bytes!("../assets/fonts/UDEVGothic-Regular.ttf");
    fonts.font_data.insert(
        "udev_gothic".to_owned(),
        egui::FontData::from_static(font_data).into(),
    );

    // Set UDEV Gothic as the preferred font for both proportional and monospace
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, "udev_gothic".to_owned());

    fonts
        .families
        .entry(egui::FontFamily::Monospace)
        .or_default()
        .insert(0, "udev_gothic".to_owned());

    ctx.set_fonts(fonts);
}

fn run_cli_mode() -> Result<(), eframe::Error> {
    println!("Running in CLI mode for testing...");

    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let messages = Arc::new(Mutex::new(VecDeque::with_capacity(100)));
        let (message_tx, mut message_rx) = mpsc::unbounded_channel::<String>();
        let messages_clone = Arc::clone(&messages);

        println!("Initializing network components...");
        if let Ok(sender) = MulticastSender::new().await {
            println!("MulticastSender initialized successfully");
            if let Ok(mut receiver) = MulticastReceiver::new().await {
                println!("MulticastReceiver initialized successfully");
                let sender = Arc::new(sender);
                let hostname = gethostname::gethostname().to_string_lossy().to_string();
                println!("Instance ID: {}", hostname);

                // Spawn receiver task
                let messages_for_receiver = Arc::clone(&messages_clone);
                let hostname_clone = hostname.clone();
                tokio::spawn(async move {
                    loop {
                        if let Ok(Some(msg)) = receiver.receive_message().await {
                            println!("Received message from {}: {}", msg.sender, msg.content);
                            // Don't show our own messages and filter out invalid messages
                            if msg.sender != hostname_clone && !msg.content.trim().is_empty() {
                                println!("Adding message from {} to history", msg.sender);
                                let mut msgs = messages_for_receiver.lock().unwrap();
                                if msgs.len() >= 100 {
                                    msgs.pop_back();
                                }
                                msgs.push_front(msg);
                            } else {
                                println!("Ignoring message from {} (own or invalid)", msg.sender);
                            }
                        }
                        tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;
                    }
                });

                // Simple CLI interface
                println!(
                    "CLI mode ready. Type messages and press Enter to send. Type 'quit' to exit."
                );
                println!("Current instance: {}", hostname);

                // Handle outgoing messages
                tokio::spawn(async move {
                    while let Some(content) = message_rx.recv().await {
                        let msg = Message::new(hostname.clone(), content);
                        println!("Sending message from {}: {}", msg.sender, msg.content);

                        // Send with burst for reliability
                        if let Err(e) = sender.send_burst(&msg, 3).await {
                            eprintln!("Failed to send message: {}", e);
                        } else {
                            println!("Message sent successfully");
                        }
                    }
                });

                // Read input from stdin
                loop {
                    let mut input = String::new();
                    if std::io::stdin().read_line(&mut input).is_ok() {
                        let input = input.trim();
                        if input == "quit" {
                            break;
                        }
                        if !input.is_empty() {
                            let _ = message_tx.send(input.to_string());
                        }

                        // Show current message history
                        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
                        let msgs = messages.lock().unwrap();
                        println!("Current message history ({} messages):", msgs.len());
                        for (i, msg) in msgs.iter().enumerate() {
                            println!(
                                "  {}: [{}] {}: {}",
                                i + 1,
                                msg.local_timestamp().format("%H:%M:%S"),
                                msg.sender,
                                msg.content
                            );
                        }
                        println!();
                    }
                }
            } else {
                eprintln!("Failed to initialize MulticastReceiver");
            }
        } else {
            eprintln!("Failed to initialize MulticastSender");
        }
    });

    Ok(())
}
