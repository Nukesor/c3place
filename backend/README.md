# c3place

Like `/r/place`, but on the c3 map.

## Prerequisites

```bash
# System packages for Arch Linux
sudo pacman -S \
    rustup \
    postgresql \
    podman \
    just \
    process-compose \
    taplo-cli \
    cargo-sort-derives \
    cargo-machete

# Rust toolchain. nightly toolchain is used for rustfmt
rustup toolchain default stable
rustup toolchain install nightly
```

## Quick Start

1. Copy .env config and adjust as needed:
   ```bash
   cp .env.example .env
   ```
1. Start a development database container using `just start-dev-database`, or setup a postgres server on your system. Make your user superuser so that it may create/drop databases.
1. Execute the server once to automatically create a default config at `$XDG_CONFIG_HOME/c3place/config.yaml`.
   ```bash
   just run
   ```
1. Create a ed25519 key pair in the config directory.
   ```bash
   cd $XDG_CONFIG_HOME/c3place
   openssl genpkey -algorithm ed25519 -out signing_key
   openssl pkey -in signing_key -pubout -out signing_key.pub
   ```
   If you plan to run the server in production, the private key doesn't need to be on the server host.
   You can copy it to a secure location and remove it from the config directory afterwards.
   The private key is later on used on the other host that creates the identity QR codes.
1. Adjust the config to your needs.
   If you want to develop and seed the database, you also need to set the `signing_key` location.
   ```yaml
   signing_key: /home/YOUR_HOME_HERE/.config/c3place/signing_key.pub
   ```

# Create, migrate and seed the database
just reset-db
# serve the API on port 3000
```

## Kiosk Mode

Open firefox in kiosk mode to disable tab switching etc, using a dedicated profile:

```sh
mkdir $profile_dir
firefox --profile $profile_dir --kiosk https://c3place.de
```

## Rendering

Creating the images:

```sh
cargo run --bin c3place -- \
    render-history \
    --start 2026-12-27T13:00:00Z \
    --end 2026-12-30T17:00:00Z \
    --secs-per-frame 6 \
    --output /path/to/timelapse \
    --floor 0
```

### Rendering to lossless AV1 compression

The `-i ../../floor_0.png` and the following `-filter_complex` line overlay the floor plan onto the video.
Remove those for a canvas-only video.

Execute the following in the output directory.

```sh
floor="floor_0"
overlay_image="../../${floor}.png"
cd $floor || exit

echo "Render av1 with overlay"
ffmpeg \
    -framerate 60 \
    -pattern_type glob \
    -i "*.webp" \
    -i "$overlay_image" \
    -filter_complex "[1:v]format=rgba,colorchannelmixer=aa=0.4[floor];[0:v][floor]overlay=0:0:format=gbrp" \
    -c:v libaom-av1 \
    -crf 0 \
    -g 600 \
    -pix_fmt gbrp \
    -enable-palette 1 \
    -cpu-used 8 \
    -row-mt 1 \
    "../${floor}_av1_overlay.webm"

echo "Render av1 without overlay"
ffmpeg \
    -framerate 60 \
    -pattern_type glob \
    -i "*.webp" \
    -c:v libaom-av1 \
    -crf 0 \
    -g 600 \
    -pix_fmt gbrp \
    -enable-palette 1 \
    -cpu-used 8 \
    -row-mt 1 \
    "../${floor}_av1.webm"
```

### Rendering to lossless VP9 compression

The `-i ../../floor_0.png` and the following `-filter_complex` line overlay the floor plan onto the video.
Remove those for a canvas-only video

```sh
floor="floor_0"
overlay_image="../../${floor}.png"
cd $floor || exit

echo "Render vp9 without overlay"
ffmpeg \
    -framerate 60 \
    -pattern_type glob \
    -i "*.webp" \
    -i "$overlay_image" \
    -filter_complex "[1:v]format=rgba,colorchannelmixer=aa=0.4[floor];[0:v][floor]overlay=0:0:format=gbrp" \
    -c:v libvpx-vp9 \
    -lossless 1 \
    -pix_fmt gbrp \
    -row-mt 1 \
    "../${floor}_vp9_overlay.webm"

echo "Render vp9 with overlay"
ffmpeg \
    -framerate 60 \
    -pattern_type glob \
    -i "*.webp" \
    -c:v libvpx-vp9 \
    -lossless 1 \
    -pix_fmt gbrp \
    -row-mt 1 \
    "../${floor}_vp9.webm"
```

### Rendering to semi-lossless VP9

Similar to the VP9 encode above, but browsers apparently reject certain color profiles, which is why we have to slim down the color ranges. Stays pixel perfect though, so it should do the job.

```sh
floor="floor_0"
overlay_image="../../${floor}.png"
cd $floor || exit 1

echo "Render vp9 mobile with overlay"
ffmpeg \
    -framerate 60 \
    -pattern_type glob \
    -i "*.webp" \
    -i "$overlay_image" \
    -filter_complex "[1:v]format=rgba,colorchannelmixer=aa=0.4[floor];[0:v][floor]overlay=0:0:format=gbrp,scale=out_color_matrix=bt709:out_range=tv:flags=bilinear+accurate_rnd,format=yuv420p" \
    -c:v libvpx-vp9 \
    -lossless 1 \
    -g 600 \
    -colorspace bt709 \
    -color_primaries bt709 \
    -color_trc iec61966-2-1 \
    -color_range tv \
    -row-mt 1 \
    "../${floor}_vp9_mobile_overlay.webm"

echo "Render vp9 mobile without overlay"
ffmpeg \
    -framerate 60 \
    -pattern_type glob \
    -i "*.webp" \
    -vf "scale=out_color_matrix=bt709:out_range=tv:flags=bilinear+accurate_rnd,format=yuv420p" \
    -c:v libvpx-vp9 \
    -lossless 1 \
    -g 600 \
    -colorspace bt709 \
    -color_primaries bt709 \
    -color_trc iec61966-2-1 \
    -color_range tv \
    -row-mt 1 \
    "../${floor}_vp9_mobile.webm"
```
