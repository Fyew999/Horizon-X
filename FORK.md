# Horizon-X

Fork của `horizon-rust/horizon` — Minecraft: Java Edition viết lại bằng Rust — với hai bản vá cho máy yếu / iGPU và một workflow build riêng trên GitHub Actions. Mã nguồn gốc giữ nguyên bản quyền LGPL-3.0 (`LICENSE`); xem `THIRD_PARTY_NOTICES.md`. Remote `origin` của repo này trỏ tới `Fyew999/Horizon-X`, không còn liên kết push/fetch với repo gốc.

## Thay đổi trong fork

### 1. Mod chạy mà không cần mở launcher

Trước đây `horizon-official` khởi động engine qua `horizon_game::main()`, gọi `main_with(Vec::new(), …)` — tức không load mod native đã cài. Mod chỉ chạy khi launcher mở vì launcher build một bản executable riêng nhúng mod.

Bản vá:

- `crates/horizon-mod-host/src/native_libraries.rs`: tách `main_with_registered(before)`. Loader native (đã kiểm tra hash/build identity trong `native-mods.json`) chạy như cũ, nhưng nhận một closure đăng ký các phần của product trước khi engine seal.
- `crates/horizon-official/src/main.rs`: dùng `horizon_mod_host::main_with_registered(|| { … register(); })` thay vì `horizon_game::main()`. Game executable tự đọc `horizon-native-mods/<id>/native-mods.json` bên cạnh file chạy, nên mod hoạt động dù launcher đóng.
- `crates/horizon-official/Cargo.toml`: thêm dependency `horizon-mod-host`.

Hệ quả: nếu thư viện native thiếu/hash sai/khác build id, game vẫn từ chối khởi động như thiết kế cũ — không bỏ qua kiểm tra an toàn.

### 2. Launcher mở được trên máy GPU yếu / iGPU

Lỗi gốc: `launcher/src/startup.rs` gọi `.expect("window")`. GPUI/wgpu tìm adapter tương thích surface; trên iGPU/Mesa cũ/remote desktop adapter có thể tồn tại nhưng không cấu hình được surface → `No GPU adapter found that can configure the display surface` → panic.

Bản vá: module `launcher/src/gpu_fallback.rs`.

- `HORIZON_GPU=auto` (mặc định): giữ nguyên renderer tự nhiên.
- `HORIZON_GPU=software`: đặt `WGPU_BACKEND=gl`, `GALLIUM_DRIVER=llvmpipe`, `LIBGL_ALWAYS_SOFTWARE=1` **trước khi** GPUI đọc môi trường. Biến nào người dùng đã đặt thì không bị ghi đè.
- Khi GPUI trả lỗi adapter/surface: thay vì panic ngay, launcher khởi động lại chính nó một lần với `HORIZON_GPU_RETRIED=1` + `HORIZON_GPU=software`. Marker chặn vòng lặp vô hạn. Lỗi không liên quan tới GPU vẫn panic như cũ.
- `HORIZON_GPU=native`: tắt tự động retry.

Các dòng `xkbcommon: … unrecognized keysym "dead_hamza"` là cảnh báo từ file Compose của hệ thống, không ngăn launcher chạy; bản vá không đụng vào cấu hình bàn phím.

## Build

Yêu cầu Rust như `tools/ci/rust-version` (1.99.1) và các dependency hệ thống của GPUI/wgpu (X11/Wayland, Vulkan/GL driver).

```bash
# Game (executable chính, tự load native mod)
cargo build --release --locked -p horizon-official

# Launcher
cargo build --release --locked --manifest-path launcher/Cargo.toml

# AppImage Linux (cần patchelf; appimagetool tự tải)
packaging/linux/appimage.sh target/release/horizon-launcher dev out/
```

GitHub Actions: `.github/workflows/horizon-x.yml` chạy trên push vào `main`, `workflow_dispatch`, và thay đổi ở `crates/**`, `launcher/**`, workflow. Artifact chứa game, launcher và AppImage (nếu đóng gói thành công). Không cần secret.

## Kiểm tra bản vá

- `cargo fmt --all -- --check` sạch.
- Unit test của fallback: `cargo test -p horizon-launcher --bin horizon-launcher gpu_fallback` (cần disk/RAM đủ để build dependency tree; máy local có thể bị giới hạn — CI là nơi build đầy đủ).
- Khi chạy thử trên iGPU: nếu vẫn báo lỗi adapter ở lần retry thứ hai, chạy tay `HORIZON_GPU=software <binary>` và gửi log; nghĩa là Mesa/llvmpipe không cấu hình được surface trên môi trường đó.
