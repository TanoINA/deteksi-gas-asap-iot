# deteksi-gas-asap-iot

Alat deteksi kebocoran gas LPG dan asap pakai NodeMCU ESP8266 dan sensor MQ-2. Data dari sensor dikirim lewat Wi-Fi ke server Rust (`axum`) buat ditampilin di web lokal, terus dikirim ke Telegram kalau statusnya masuk `Waspada` atau `Bahaya`.

## Isi folder
- `backend/`: server HTTP (`axum`) sekaligus halaman web (`static/index.html`) yang ikut ter-compile jadi satu binary.
- `firmware/esp8266_mq2.ino`: kode Arduino IDE buat NodeMCU ESP8266, MQ-2 di `A0`, buzzer di `D1`, dan LED merah di `D2`.
- `tools/simulate_sensor.py`: simulator Python buat ngetes server sebelum alatnya dirakit.

## Cara jalanin server
Bisa di Windows maupun Linux (Fedora, Zorin, dll.), selama Rust sudah terpasang:

```bash
cd backend
cargo run --release
```

Buka `http://127.0.0.1:3000` di browser. Kalau mau dibuka dari HP yang satu Wi-Fi, ganti `127.0.0.1` pakai IP laptop/komputer.

## Ngetes tanpa alat
Nyalain servernya dulu, lalu di terminal lain:

```bash
python tools/simulate_sensor.py
```

Mau kirim satu angka saja juga bisa:

```bash
python tools/simulate_sensor.py --ppm 780
```

## Config (opsional)
Kalau mau ubah port, ambang batas, atau aktifin notif Telegram, set environment variable ini sebelum jalanin server:

```text
PORT=3000
THRESHOLD_WASPADA=300
THRESHOLD_BAHAYA=700
ALERT_COOLDOWN_SECS=60
TELEGRAM_BOT_TOKEN=<token_dari_botfather>
TELEGRAM_CHAT_ID=<chat_id_tujuan>
```
