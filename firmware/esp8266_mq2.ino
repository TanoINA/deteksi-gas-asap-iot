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

int baselineAdc = 120;

void setup() {
  Serial.begin(115200);
  pinMode(PIN_BUZZER, OUTPUT);
  pinMode(PIN_LED, OUTPUT);
  digitalWrite(PIN_BUZZER, LOW);
  digitalWrite(PIN_LED, LOW);

  WiFi.begin(WIFI_SSID, WIFI_PASS);
  Serial.print("Menghubungkan Wi-Fi");
  while (WiFi.status() != WL_CONNECTED) {
    delay(500);
    Serial.print(".");
  }
  Serial.println("\nWi-Fi terhubung. IP: " + WiFi.localIP().toString());

  // Kalibrasi sederhana udara bersih (rata-rata 10 pembacaan awal)
  long sum = 0;
  for (int i = 0; i < 10; i++) {
    sum += analogRead(PIN_MQ2);
    delay(200);
  }
  baselineAdc = sum / 10;
  Serial.println("Baseline ADC udara bersih: " + String(baselineAdc));
}

float estimatePpm(int rawAdc) {
  int delta = max(0, rawAdc - baselineAdc);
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
  int rawAdc = analogRead(PIN_MQ2);
  float ppm = estimatePpm(rawAdc);
  updateLocalAlarm(ppm);

  if (WiFi.status() == WL_CONNECTED) {
    WiFiClient client;
    HTTPClient http;
    http.begin(client, SERVER_URL);
    http.addHeader("Content-Type", "application/json");

    String body = "{\"device_id\":\"" + String(DEVICE_ID) +
                  "\",\"raw_adc\":" + String(rawAdc) +
                  ",\"ppm\":" + String(ppm, 1) + "}";

    int code = http.POST(body);
    Serial.printf("ADC=%d PPM=%.1f HTTP=%d\n", rawAdc, ppm, code);
    http.end();
  }

  delay(2000);
}
