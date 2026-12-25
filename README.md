# COMMAND FRONTLINE

Game chiến thuật thời gian thực 3D nhỏ, viết bằng Rust và [Bevy](https://bevy.org) 0.18.
Phá hủy căn cứ đỏ và giữ căn cứ xanh.

## Chạy trên macOS

```sh
xcode-select --install                                          # công cụ biên dịch của Apple
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh  # cài Rust, rồi mở lại Terminal
cargo run --release                                             # chạy trong thư mục dự án
```

Lần biên dịch đầu tải Bevy nên mất vài phút.

Đóng gói thành ứng dụng: `./scripts/package_macos.sh`, kết quả nằm trong `dist/`.
Ứng dụng chỉ được ký tạm (ad-hoc), chưa notarize. Máy khác tải về sẽ bị Gatekeeper chặn;
mở Cài đặt hệ thống > Quyền riêng tư & Bảo mật và chọn "Vẫn mở".

## Điều khiển

| Phím / chuột | Tác dụng |
|---|---|
| Chuột trái, kéo khung | Chọn quân (giữ Shift để chọn thêm) |
| Chuột phải (trackpad: bấm hai ngón) | Di chuyển, hoặc tấn công nếu bấm vào địch |
| Space / T | Mua lính (100) / xe tăng (300) |
| Q / Esc | Chọn tất cả / bỏ chọn |
| WASD hoặc phím mũi tên, con lăn | Di chuyển camera, thu phóng |
| P / R | Tạm dừng / về menu (khi đang dừng hoặc hết ván) |
| 1, 2, 3 | Chọn độ khó ở menu |

## Luật chơi

- Mỗi 3 giây bạn nhận 60 tiền. Tối đa 40 quân.
- Căn cứ tự bắn địch ở gần.
- AI mua quân, phòng thủ và tấn công theo đợt.

## Cấu trúc

- `src/sim.rs`: luật chơi và AI (Rust thuần, có kiểm thử: `cargo test`)
- `src/main.rs`: đồ họa, điều khiển, giao diện

Giấy phép: MIT.
