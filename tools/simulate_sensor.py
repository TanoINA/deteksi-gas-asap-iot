import argparse
import json
import time
import urllib.request


def send_reading(url: str, device_id: str, raw_adc: int, ppm: float):
    payload = json.dumps({
        "device_id": device_id,
        "raw_adc": raw_adc,
        "ppm": ppm,
    }).encode("utf-8")
    req = urllib.request.Request(
        url,
        data=payload,
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=10) as resp:
        data = json.loads(resp.read().decode("utf-8"))
        print(f"HTTP {resp.status} -> device={data['device_id']} adc={data['raw_adc']} ppm={data['ppm']} status={data['status']}")


def main():
    ap = argparse.ArgumentParser(description="Simulator sensor MQ-2 (HTTP JSON) untuk uji backend sebelum alat fisik siap.")
    ap.add_argument("--url", default="http://127.0.0.1:3000/api/sensor", help="Endpoint backend POST /api/sensor")
    ap.add_argument("--device", default="sim-esp8266-01", help="ID perangkat")
    ap.add_argument("--ppm", type=float, default=None, help="Kirim satu nilai PPM tertentu")
    ap.add_argument("--interval", type=float, default=1.5, help="Jeda antar kiriman pada mode demo (detik)")
    args = ap.parse_args()

    if args.ppm is not None:
        adc = int(min(1023, max(100, 120 + args.ppm / 1.8)))
        send_reading(args.url, args.device, adc, args.ppm)
        return

    # Mode demo: Aman -> Waspada -> Bahaya -> Aman
    demo_steps = [110.0, 185.0, 340.0, 520.0, 760.0, 840.0, 410.0, 150.0]
    for ppm in demo_steps:
        adc = int(min(1023, 120 + ppm / 1.8))
        send_reading(args.url, args.device, adc, ppm)
        time.sleep(args.interval)


if __name__ == "__main__":
    main()
