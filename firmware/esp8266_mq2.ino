/*
 * Firmware Starter - Sistem Deteksi Kebocoran Gas dan Asap Berbasis IoT
 * Board  : NodeMCU ESP8266 (Arduino IDE)
 * Pinout :
 *   - MQ-2 AO     -> A0
 *   - Buzzer 5V   -> D1 (GPIO5)
 *   - LED Merah   -> D2 (GPIO4)
 */

#include <ESP8266WiFi.h>
#include <ESP8266HTTPClient.h>
#include <WiFiClient.h>

const char* WIFI_SSID = "NAMA_WIFI";
const char* WIFI_PASS = "PASSWORD_WIFI";
const char* SERVER_URL = "http://192.168.1.10:3000/api/sensor";
const char* DEVICE_ID  = "esp8266-01";

const int PIN_MQ2    = A0;
const int PIN_BUZZER = D1;
const int PIN_LED    = D2;

const float THRESHOLD_WASPADA = 300.0;
const float THRESHOLD_BAHAYA  = 700.0;

const unsigned long WIFI_CONNECT_TIMEOUT_MS = 15000;
const unsigned long WIFI_RETRY_INTERVAL_MS  = 10000;
const uint16_t HTTP_TIMEOUT_MS              = 3000;

int baselineAdc = 120;
unsigned long lastWifiRetry = 0;

int readMq2Adc() {
  long sum = 0;
  for (int i = 0; i < 5; i++) {
    sum += analogRead(PIN_MQ2);
    delay(10);
  }
  return (int)(sum / 5);
}

void setup() {
  Serial.begin(115200);
  pinMode(PIN_BUZZER, OUTPUT);
  pinMode(PIN_LED, OUTPUT);
  digitalWrite(PIN_BUZZER, LOW);
  digitalWrite(PIN_LED, LOW);

  WiFi.mode(WIFI_STA);
  WiFi.setAutoReconnect(true);
  WiFi.persistent(false);
  WiFi.begin(WIFI_SSID, WIFI_PASS);

  Serial.print("Menghubungkan Wi-Fi");
  unsigned long start = millis();
  while (WiFi.status() != WL_CONNECTED && millis() - start < WIFI_CONNECT_TIMEOUT_MS) {
    delay(500);
    Serial.print(".");
  }
  if (WiFi.status() == WL_CONNECTED) {
    Serial.println("\nWi-Fi terhubung. IP: " + WiFi.localIP().toString());
  } else {
    Serial.println("\nWi-Fi belum terhubung, alarm lokal tetap aktif dan akan coba ulang otomatis.");
    lastWifiRetry = millis();
  }

  // Catatan: sensor MQ-2 butuh pemanasan awal sekitar 20-30 detik saat baru dinyalakan.
  long sum = 0;
  for (int i = 0; i < 10; i++) {
    sum += readMq2Adc();
    delay(200);
  }
  baselineAdc = (int)(sum / 10);
  Serial.println("Baseline ADC udara bersih: " + String(baselineAdc));
}

float estimatePpm(int rawAdc) {
  int delta = rawAdc - baselineAdc;
  if (delta < 0) {
    delta = 0;
  }
  // Pemetaan awal proporsional untuk pengujian prototipe (disesuaikan saat kalibrasi fisik)
  return (float)delta * 1.8;
}

void updateLocalAlarm(float ppm) {
  if (ppm >= THRESHOLD_BAHAYA) {
    digitalWrite(PIN_LED, HIGH);
    digitalWrite(PIN_BUZZER, HIGH);
  } else if (ppm >= THRESHOLD_WASPADA) {
    digitalWrite(PIN_LED, HIGH);
    digitalWrite(PIN_BUZZER, LOW);
  } else {
    digitalWrite(PIN_LED, LOW);
    digitalWrite(PIN_BUZZER, LOW);
  }
}

void loop() {
  int rawAdc = readMq2Adc();
  float ppm = estimatePpm(rawAdc);
  updateLocalAlarm(ppm);

  if (WiFi.status() == WL_CONNECTED) {
    WiFiClient client;
    HTTPClient http;
    http.setTimeout(HTTP_TIMEOUT_MS);
    http.begin(client, SERVER_URL);
    http.addHeader("Content-Type", "application/json");

    String body = "{\"device_id\":\"" + String(DEVICE_ID) +
                  "\",\"raw_adc\":" + String(rawAdc) +
                  ",\"ppm\":" + String(ppm, 1) + "}";

    int code = http.POST(body);
    if (code <= 0) {
      Serial.printf("ADC=%d PPM=%.1f HTTP_ERR=%s\n", rawAdc, ppm, http.errorToString(code).c_str());
    } else if (code != 201) {
      Serial.printf("ADC=%d PPM=%.1f HTTP_UNEXPECTED=%d\n", rawAdc, ppm, code);
    } else {
      Serial.printf("ADC=%d PPM=%.1f HTTP=%d\n", rawAdc, ppm, code);
    }
    http.end();
  } else if (millis() - lastWifiRetry >= WIFI_RETRY_INTERVAL_MS) {
    lastWifiRetry = millis();
    Serial.println("Mencoba menghubungkan ulang Wi-Fi...");
    WiFi.begin(WIFI_SSID, WIFI_PASS);
  }

  delay(2000);
}
