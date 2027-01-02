import argparse
import json
import sys
import time
import urllib.error
import urllib.request


def send_reading(url: str, device_id: str, raw_adc: int, ppm: float) -> bool:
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
    try:
        with urllib.request.urlopen(req, timeout=10) as resp:
            data = json.loads(resp.read().decode("utf-8"))
            print(f"HTTP {resp.status} -> device={data['device_id']} adc={data['raw_adc']} ppm={data['ppm']} status={data['status']}")
            return True
    except urllib.error.HTTPError as e:
        body = e.read().decode("utf-8", errors="replace").strip()
        print(f"HTTP {e.code} -> {body}")
        return False
    except urllib.error.URLError as e:
        print(f"Gagal terhubung ke {url} ({e.reason}). Pastikan server backend sudah jalan.")
        return False


def main():
    ap = argparse.ArgumentParser(description="Simulator sensor MQ-2 (HTTP JSON) untuk uji backend sebelum alat fisik siap.")
    ap.add_argument("--url", default="http://127.0.0.1:3000/api/sensor", help="Endpoint backend POST /api/sensor")
    ap.add_argument("--device", default="sim-esp8266-01", help="ID perangkat")
    ap.add_argument("--ppm", type=float, default=None, help="Kirim satu nilai PPM tertentu")
    ap.add_argument("--interval", type=float, default=1.5, help="Jeda antar kiriman pada mode demo (detik)")
    args = ap.parse_args()

    if args.ppm is not None:
        adc = int(min(1023, max(0, 120 + args.ppm / 1.8)))
        if not send_reading(args.url, args.device, adc, args.ppm):
            sys.exit(1)
        return

    # Mode demo: Aman -> Waspada -> Bahaya -> Aman
    demo_steps = [110.0, 185.0, 340.0, 520.0, 760.0, 840.0, 410.0, 150.0]
    ok = True
    for ppm in demo_steps:
        adc = int(min(1023, max(0, 120 + ppm / 1.8)))
        if not send_reading(args.url, args.device, adc, ppm):
            ok = False
            break
        time.sleep(args.interval)
    if not ok:
        sys.exit(1)


if __name__ == "__main__":
    main()
