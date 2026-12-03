<p align="center">
<img height="500px" src="images/sonora.png"/>
</p>

<h1 align="center">Sonora</h1>
<p align="center" style="font-size: 20px;">
Spotify controller for macOS on the menu-bar.
</p>
<p align="center" style="font-size: 16px;">
Native macOS (AppKit) + Rust.
</p>

## Why?

I mostly listen to Spotify on my phone with airpods on. Mainly because the desktop app always eats away the few gigabytes I have left on my Mac's SSD, and the Spotify desktop app too takes way more resources than I'd like it to. (3GB for an app I don't even see half the time is insane)

Listening on phone works mostly, but it got annoying having to get to my phone everytime I just wanted to check what's currently playing. So I built this as a small menu-bar app for just what I need: It puts the song in the macOS media-center so I can control playing/pausing without my phone. Nothing more than that. Not even playback.

## Download

You can download the latest version from [releases](https://github.com/Dev-Siri/sonora/releases).

## Getting Started

Clone the repository.

```sh
$ git clone https://github.com/Dev-Siri/sonora
```

For working with the actual code and compiling the app from source, you will need to be on macOS with Rust 1.85+ installed. Then,

```sh
# run in debug mode
$ cargo run

# or build for prod
$ cargo build
```

## License

This project is [MIT](LICENSE) licensed.
