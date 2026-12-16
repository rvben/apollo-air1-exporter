use anyhow::Result;
use prometheus::{Encoder, GaugeVec, IntGaugeVec, Opts, Registry, TextEncoder};
use std::collections::HashMap;
use std::sync::RwLock;
use tracing::{debug, error};

use crate::apollo::ApolloStatus;
use crate::aqi::{self, AqiCategory};

/// Tracks previous AQI state for a device to enable cleanup of stale metrics
#[derive(Clone, Debug)]
struct AqiState {
    category: AqiCategory,
    primary_pollutant: String,
}

pub struct Metrics {
    registry: Registry,

    // Device status
    device_up: IntGaugeVec,

    // Air quality metrics
    co2_ppm: GaugeVec,
    pm1_0_ugm3: GaugeVec,
    pm2_5_ugm3: GaugeVec,
    pm10_0_ugm3: GaugeVec,
    pm_0_3_to_1_ugm3: GaugeVec,
    pm_1_to_2_5_ugm3: GaugeVec,
    pm_2_5_to_4_ugm3: GaugeVec,
    pm_4_to_10_ugm3: GaugeVec,
    carbon_monoxide_ppm: GaugeVec,
    methane_ppm: GaugeVec,
    ethanol_ppm: GaugeVec,
    hydrogen_ppm: GaugeVec,
    ammonia_ppm: GaugeVec,
    nitrogen_dioxide_ppm: GaugeVec,
    voc_index: GaugeVec,
    nox_index: GaugeVec,

    // Environmental metrics
    temperature_celsius: GaugeVec,
    humidity_percent: GaugeVec,
    pressure_hpa: GaugeVec,
    illuminance_lux: GaugeVec,

    // Device metrics
    esp_temperature_celsius: GaugeVec,
    wifi_rssi_dbm: IntGaugeVec,

    // Air Quality Index - restructured for proper Prometheus semantics
    aqi: GaugeVec,      // Overall AQI value (device, host only)
    aqi_pm25: GaugeVec, // PM2.5 sub-AQI
    aqi_pm10: GaugeVec, // PM10 sub-AQI
    aqi_info: GaugeVec, // Info metric with category/pollutant labels

    // State tracking for cleaning up stale AQI info metrics
    previous_aqi_state: RwLock<HashMap<(String, String), AqiState>>,
}

impl Metrics {
    pub fn new() -> Result<Self> {
        let registry = Registry::new();

        let device_up = IntGaugeVec::new(
            Opts::new(
                "apollo_air1_device_up",
                "Whether the Apollo Air-1 device is reachable (1) or not (0)",
            ),
            &["device", "host"],
        )?;
        registry.register(Box::new(device_up.clone()))?;

        // Air Quality Metrics
        let co2_ppm = GaugeVec::new(
            Opts::new(
                "apollo_air1_co2_ppm",
                "CO2 concentration in parts per million",
            ),
            &["device", "host"],
        )?;
        registry.register(Box::new(co2_ppm.clone()))?;

        let pm1_0_ugm3 = GaugeVec::new(
            Opts::new(
                "apollo_air1_pm1_0_ugm3",
                "PM1.0 particulate matter in micrograms per cubic meter",
            ),
            &["device", "host"],
        )?;
        registry.register(Box::new(pm1_0_ugm3.clone()))?;

        let pm2_5_ugm3 = GaugeVec::new(
            Opts::new(
                "apollo_air1_pm2_5_ugm3",
                "PM2.5 particulate matter in micrograms per cubic meter",
            ),
            &["device", "host"],
        )?;
        registry.register(Box::new(pm2_5_ugm3.clone()))?;

        let pm10_0_ugm3 = GaugeVec::new(
            Opts::new(
                "apollo_air1_pm10_0_ugm3",
                "PM10 particulate matter in micrograms per cubic meter",
            ),
            &["device", "host"],
        )?;
        registry.register(Box::new(pm10_0_ugm3.clone()))?;

        let pm_0_3_to_1_ugm3 = GaugeVec::new(
            Opts::new(
                "apollo_air1_pm_0_3_to_1_ugm3",
                "PM 0.3 to 1 particulate matter in micrograms per cubic meter",
            ),
            &["device", "host"],
        )?;
        registry.register(Box::new(pm_0_3_to_1_ugm3.clone()))?;

        let pm_1_to_2_5_ugm3 = GaugeVec::new(
            Opts::new(
                "apollo_air1_pm_1_to_2_5_ugm3",
                "PM 1 to 2.5 particulate matter in micrograms per cubic meter",
            ),
            &["device", "host"],
        )?;
        registry.register(Box::new(pm_1_to_2_5_ugm3.clone()))?;

        let pm_2_5_to_4_ugm3 = GaugeVec::new(
            Opts::new(
                "apollo_air1_pm_2_5_to_4_ugm3",
                "PM 2.5 to 4 particulate matter in micrograms per cubic meter",
            ),
            &["device", "host"],
        )?;
        registry.register(Box::new(pm_2_5_to_4_ugm3.clone()))?;

        let pm_4_to_10_ugm3 = GaugeVec::new(
            Opts::new(
                "apollo_air1_pm_4_to_10_ugm3",
                "PM 4 to 10 particulate matter in micrograms per cubic meter",
            ),
            &["device", "host"],
        )?;
        registry.register(Box::new(pm_4_to_10_ugm3.clone()))?;

        let carbon_monoxide_ppm = GaugeVec::new(
            Opts::new(
                "apollo_air1_carbon_monoxide_ppm",
                "Carbon Monoxide in parts per million",
            ),
            &["device", "host"],
        )?;
        registry.register(Box::new(carbon_monoxide_ppm.clone()))?;

        let methane_ppm = GaugeVec::new(
            Opts::new("apollo_air1_methane_ppm", "Methane in parts per million"),
            &["device", "host"],
        )?;
        registry.register(Box::new(methane_ppm.clone()))?;

        let ethanol_ppm = GaugeVec::new(
            Opts::new("apollo_air1_ethanol_ppm", "Ethanol in parts per million"),
            &["device", "host"],
        )?;
        registry.register(Box::new(ethanol_ppm.clone()))?;

        let hydrogen_ppm = GaugeVec::new(
            Opts::new("apollo_air1_hydrogen_ppm", "Hydrogen in parts per million"),
            &["device", "host"],
        )?;
        registry.register(Box::new(hydrogen_ppm.clone()))?;

        let ammonia_ppm = GaugeVec::new(
            Opts::new("apollo_air1_ammonia_ppm", "Ammonia in parts per million"),
            &["device", "host"],
        )?;
        registry.register(Box::new(ammonia_ppm.clone()))?;

        let nitrogen_dioxide_ppm = GaugeVec::new(
            Opts::new(
                "apollo_air1_nitrogen_dioxide_ppm",
                "Nitrogen Dioxide in parts per million",
            ),
            &["device", "host"],
        )?;
        registry.register(Box::new(nitrogen_dioxide_ppm.clone()))?;

        let voc_index = GaugeVec::new(
            Opts::new("apollo_air1_voc_index", "Volatile Organic Compounds index"),
            &["device", "host"],
        )?;
        registry.register(Box::new(voc_index.clone()))?;

        let nox_index = GaugeVec::new(
            Opts::new("apollo_air1_nox_index", "Nitrogen Oxides index"),
            &["device", "host"],
        )?;
        registry.register(Box::new(nox_index.clone()))?;

        // Environmental Metrics
        let temperature_celsius = GaugeVec::new(
            Opts::new(
                "apollo_air1_temperature_celsius",
                "Temperature in degrees Celsius",
            ),
            &["device", "host"],
        )?;
        registry.register(Box::new(temperature_celsius.clone()))?;

        let humidity_percent = GaugeVec::new(
            Opts::new(
                "apollo_air1_humidity_percent",
                "Relative humidity percentage",
            ),
            &["device", "host"],
        )?;
        registry.register(Box::new(humidity_percent.clone()))?;

        let pressure_hpa = GaugeVec::new(
            Opts::new(
                "apollo_air1_pressure_hpa",
                "Atmospheric pressure in hectopascals",
            ),
            &["device", "host"],
        )?;
        registry.register(Box::new(pressure_hpa.clone()))?;

        let illuminance_lux = GaugeVec::new(
            Opts::new("apollo_air1_illuminance_lux", "Illuminance in lux"),
            &["device", "host"],
        )?;
        registry.register(Box::new(illuminance_lux.clone()))?;

        // Device Metrics
        let esp_temperature_celsius = GaugeVec::new(
            Opts::new(
                "apollo_air1_esp_temperature_celsius",
                "ESP32 internal temperature in degrees Celsius",
            ),
            &["device", "host"],
        )?;
        registry.register(Box::new(esp_temperature_celsius.clone()))?;

        let wifi_rssi_dbm = IntGaugeVec::new(
            Opts::new("apollo_air1_wifi_rssi_dbm", "WiFi signal strength in dBm"),
            &["device", "host"],
        )?;
        registry.register(Box::new(wifi_rssi_dbm.clone()))?;

        // Air Quality Index - Overall value
        let aqi = GaugeVec::new(
            Opts::new(
                "apollo_air1_aqi",
                "Air Quality Index based on PM2.5 and PM10",
            ),
            &["device", "host"],
        )?;
        registry.register(Box::new(aqi.clone()))?;

        // Air Quality Index - PM2.5 sub-index
        let aqi_pm25 = GaugeVec::new(
            Opts::new("apollo_air1_aqi_pm25", "Air Quality Index for PM2.5"),
            &["device", "host"],
        )?;
        registry.register(Box::new(aqi_pm25.clone()))?;

        // Air Quality Index - PM10 sub-index
        let aqi_pm10 = GaugeVec::new(
            Opts::new("apollo_air1_aqi_pm10", "Air Quality Index for PM10"),
            &["device", "host"],
        )?;
        registry.register(Box::new(aqi_pm10.clone()))?;

        // Air Quality Index - Info metric with category labels
        let aqi_info = GaugeVec::new(
            Opts::new(
                "apollo_air1_aqi_info",
                "AQI category information (value always 1, use labels for category)",
            ),
            &["device", "host", "category", "primary_pollutant"],
        )?;
        registry.register(Box::new(aqi_info.clone()))?;

        Ok(Self {
            registry,
            device_up,
            co2_ppm,
            pm1_0_ugm3,
            pm2_5_ugm3,
            pm10_0_ugm3,
            pm_0_3_to_1_ugm3,
            pm_1_to_2_5_ugm3,
            pm_2_5_to_4_ugm3,
            pm_4_to_10_ugm3,
            carbon_monoxide_ppm,
            methane_ppm,
            ethanol_ppm,
            hydrogen_ppm,
            ammonia_ppm,
            nitrogen_dioxide_ppm,
            voc_index,
            nox_index,
            temperature_celsius,
            humidity_percent,
            pressure_hpa,
            illuminance_lux,
            esp_temperature_celsius,
            wifi_rssi_dbm,
            aqi,
            aqi_pm25,
            aqi_pm10,
            aqi_info,
            previous_aqi_state: RwLock::new(HashMap::new()),
        })
    }

    pub fn update_device(&self, host: &str, status: &ApolloStatus) -> Result<()> {
        debug!(
            "Updating metrics for device: {} ({})",
            status.device_name, host
        );

        // Sensors the device did not report this poll must not keep an old value
        self.clear_readings(status.device_name.as_str(), host);

        // Device is up
        self.device_up
            .with_label_values(&[status.device_name.as_str(), host])
            .set(1);

        // Collect PM values for AQI calculation
        let mut pm25_value: Option<f64> = None;
        let mut pm10_value: Option<f64> = None;

        // Update each available sensor
        for (sensor_id, sensor_value) in &status.sensors {
            match sensor_id.as_str() {
                "co2" => {
                    self.co2_ppm
                        .with_label_values(&[status.device_name.as_str(), host])
                        .set(sensor_value.value);
                }
                "pm__1_m_weight_concentration" => {
                    self.pm1_0_ugm3
                        .with_label_values(&[status.device_name.as_str(), host])
                        .set(sensor_value.value);
                }
                "pm__2_5_m_weight_concentration" => {
                    self.pm2_5_ugm3
                        .with_label_values(&[status.device_name.as_str(), host])
                        .set(sensor_value.value);
                    pm25_value = Some(sensor_value.value);
                }
                "pm__10_m_weight_concentration" => {
                    self.pm10_0_ugm3
                        .with_label_values(&[status.device_name.as_str(), host])
                        .set(sensor_value.value);
                    pm10_value = Some(sensor_value.value);
                }
                "pm_0_3_to_1__m" => {
                    self.pm_0_3_to_1_ugm3
                        .with_label_values(&[status.device_name.as_str(), host])
                        .set(sensor_value.value);
                }
                "pm_1_to_2_5__m" => {
                    self.pm_1_to_2_5_ugm3
                        .with_label_values(&[status.device_name.as_str(), host])
                        .set(sensor_value.value);
                }
                "pm_2_5_to_4__m" => {
                    self.pm_2_5_to_4_ugm3
                        .with_label_values(&[status.device_name.as_str(), host])
                        .set(sensor_value.value);
                }
                "pm_4_to_10__m" => {
                    self.pm_4_to_10_ugm3
                        .with_label_values(&[status.device_name.as_str(), host])
                        .set(sensor_value.value);
                }
                "carbon_monoxide" => {
                    self.carbon_monoxide_ppm
                        .with_label_values(&[status.device_name.as_str(), host])
                        .set(sensor_value.value);
                }
                "methane" => {
                    self.methane_ppm
                        .with_label_values(&[status.device_name.as_str(), host])
                        .set(sensor_value.value);
                }
                "ethanol" => {
                    self.ethanol_ppm
                        .with_label_values(&[status.device_name.as_str(), host])
                        .set(sensor_value.value);
                }
                "hydrogen" => {
                    self.hydrogen_ppm
                        .with_label_values(&[status.device_name.as_str(), host])
                        .set(sensor_value.value);
                }
                "ammonia" => {
                    self.ammonia_ppm
                        .with_label_values(&[status.device_name.as_str(), host])
                        .set(sensor_value.value);
                }
                "nitrogen_dioxide" => {
                    self.nitrogen_dioxide_ppm
                        .with_label_values(&[status.device_name.as_str(), host])
                        .set(sensor_value.value);
                }
                "sen55_voc" => {
                    self.voc_index
                        .with_label_values(&[status.device_name.as_str(), host])
                        .set(sensor_value.value);
                }
                "sen55_nox" => {
                    self.nox_index
                        .with_label_values(&[status.device_name.as_str(), host])
                        .set(sensor_value.value);
                }
                "sen55_temperature" => {
                    self.temperature_celsius
                        .with_label_values(&[status.device_name.as_str(), host])
                        .set(sensor_value.value);
                }
                "sen55_humidity" => {
                    self.humidity_percent
                        .with_label_values(&[status.device_name.as_str(), host])
                        .set(sensor_value.value);
                }
                "dps310_pressure" => {
                    self.pressure_hpa
                        .with_label_values(&[status.device_name.as_str(), host])
                        .set(sensor_value.value);
                }
                "illuminance" => {
                    self.illuminance_lux
                        .with_label_values(&[status.device_name.as_str(), host])
                        .set(sensor_value.value);
                }
                "esp_temperature" => {
                    self.esp_temperature_celsius
                        .with_label_values(&[status.device_name.as_str(), host])
                        .set(sensor_value.value);
                }
                "rssi" => {
                    self.wifi_rssi_dbm
                        .with_label_values(&[status.device_name.as_str(), host])
                        .set(sensor_value.value as i64);
                }
                _ => {
                    debug!("Unknown sensor: {} = {}", sensor_id, sensor_value.value);
                }
            }
        }

        // Calculate and update AQI if PM data is available
        if let Some(aqi_result) = aqi::calculate_aqi(pm25_value, pm10_value) {
            self.update_aqi(&status.device_name, host, &aqi_result);
        }

        Ok(())
    }

    /// Updates AQI metrics with proper cleanup of stale info labels
    fn update_aqi(&self, device: &str, host: &str, result: &aqi::AqiResult) {
        let key = (device.to_string(), host.to_string());

        // Remove previous info metric if category or pollutant changed
        {
            let state_guard = self.previous_aqi_state.read().unwrap();
            if let Some(prev) = state_guard.get(&key)
                && (prev.category != result.category
                    || prev.primary_pollutant != result.primary_pollutant)
            {
                // State changed - remove old info metric
                let _ = self.aqi_info.remove_label_values(&[
                    device,
                    host,
                    prev.category.as_str(),
                    &prev.primary_pollutant,
                ]);
                debug!(
                    "Removed stale AQI info metric for {} (was {:?}/{})",
                    device, prev.category, prev.primary_pollutant
                );
            }
        }

        // Set overall AQI value
        self.aqi.with_label_values(&[device, host]).set(result.aqi);

        // Set per-pollutant sub-AQIs
        if let Some(pm25_aqi) = result.pm25_aqi {
            self.aqi_pm25
                .with_label_values(&[device, host])
                .set(pm25_aqi);
        }
        if let Some(pm10_aqi) = result.pm10_aqi {
            self.aqi_pm10
                .with_label_values(&[device, host])
                .set(pm10_aqi);
        }

        // Set info metric (always value 1)
        self.aqi_info
            .with_label_values(&[
                device,
                host,
                result.category.as_str(),
                &result.primary_pollutant,
            ])
            .set(1.0);

        // Update tracked state
        {
            let mut state_guard = self.previous_aqi_state.write().unwrap();
            state_guard.insert(
                key,
                AqiState {
                    category: result.category.clone(),
                    primary_pollutant: result.primary_pollutant.clone(),
                },
            );
        }
    }

    /// Removes every reading of one device, so an unreachable device or a
    /// sensor that stopped reporting exposes no value rather than its last one.
    fn clear_readings(&self, device: &str, host: &str) {
        let labels = [device, host];
        for gauge in [
            &self.co2_ppm,
            &self.pm1_0_ugm3,
            &self.pm2_5_ugm3,
            &self.pm10_0_ugm3,
            &self.pm_0_3_to_1_ugm3,
            &self.pm_1_to_2_5_ugm3,
            &self.pm_2_5_to_4_ugm3,
            &self.pm_4_to_10_ugm3,
            &self.carbon_monoxide_ppm,
            &self.methane_ppm,
            &self.ethanol_ppm,
            &self.hydrogen_ppm,
            &self.ammonia_ppm,
            &self.nitrogen_dioxide_ppm,
            &self.voc_index,
            &self.nox_index,
            &self.temperature_celsius,
            &self.humidity_percent,
            &self.pressure_hpa,
            &self.illuminance_lux,
            &self.esp_temperature_celsius,
            &self.aqi,
            &self.aqi_pm25,
            &self.aqi_pm10,
        ] {
            let _ = gauge.remove_label_values(&labels);
        }
        let _ = self.wifi_rssi_dbm.remove_label_values(&labels);

        let key = (device.to_string(), host.to_string());
        if let Some(prev) = self.previous_aqi_state.write().unwrap().remove(&key) {
            let _ = self.aqi_info.remove_label_values(&[
                device,
                host,
                prev.category.as_str(),
                &prev.primary_pollutant,
            ]);
        }
    }

    pub fn mark_device_down(&self, device_name: &str, host: &str) {
        error!("Marking device {} as down", device_name);
        self.clear_readings(device_name, host);
        self.device_up
            .with_label_values(&[device_name, host])
            .set(0);
    }

    pub fn gather(&self) -> Result<String> {
        let encoder = TextEncoder::new();
        let metric_families = self.registry.gather();
        let mut buffer = Vec::new();
        encoder.encode(&metric_families, &mut buffer)?;
        String::from_utf8(buffer).map_err(|e| e.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apollo::{ApolloStatus, SensorValue};
    use std::collections::HashMap;

    #[test]
    fn test_metrics_update() {
        let metrics = Metrics::new().unwrap();

        let mut sensors = HashMap::new();
        sensors.insert(
            "co2".to_string(),
            SensorValue {
                value: 450.0,
                unit: "ppm".to_string(),
                name: "CO2".to_string(),
            },
        );
        sensors.insert(
            "sen55_temperature".to_string(),
            SensorValue {
                value: 22.5,
                unit: "°C".to_string(),
                name: "Temperature".to_string(),
            },
        );
        sensors.insert(
            "sen55_humidity".to_string(),
            SensorValue {
                value: 45.0,
                unit: "%".to_string(),
                name: "Humidity".to_string(),
            },
        );
        sensors.insert(
            "pm__2_5_m_weight_concentration".to_string(),
            SensorValue {
                value: 12.5,
                unit: "µg/m³".to_string(),
                name: "PM2.5".to_string(),
            },
        );

        let status = ApolloStatus {
            sensors,
            device_name: "Test Device".to_string(),
        };

        metrics.update_device("192.168.1.100", &status).unwrap();

        let output = metrics.gather().unwrap();
        assert!(output.contains("apollo_air1_device_up"));
        assert!(output.contains("apollo_air1_co2_ppm"));
        assert!(output.contains("apollo_air1_temperature_celsius"));
        assert!(output.contains("apollo_air1_humidity_percent"));
        assert!(output.contains("apollo_air1_pm2_5_ugm3"));
        assert!(output.contains("apollo_air1_aqi"));
        assert!(output.contains("450")); // CO2 value
        assert!(output.contains("22.5")); // Temperature value
        assert!(output.contains("45")); // Humidity value
        assert!(output.contains("12.5")); // PM2.5 value
    }

    fn status_with(device: &str, readings: &[(&str, f64)]) -> ApolloStatus {
        let sensors = readings
            .iter()
            .map(|(id, value)| {
                (
                    id.to_string(),
                    SensorValue {
                        value: *value,
                        unit: String::new(),
                        name: id.to_string(),
                    },
                )
            })
            .collect();
        ApolloStatus {
            sensors,
            device_name: device.to_string(),
        }
    }

    #[test]
    fn down_device_exposes_no_stale_readings() {
        let metrics = Metrics::new().unwrap();
        let host = "http://192.0.2.13";
        metrics
            .update_device(
                host,
                &status_with(
                    "Bedroom",
                    &[("co2", 812.0), ("pm__2_5_m_weight_concentration", 20.0)],
                ),
            )
            .unwrap();
        assert!(metrics.gather().unwrap().contains("apollo_air1_co2_ppm{"));

        metrics.mark_device_down("Bedroom", host);

        let output = metrics.gather().unwrap();
        assert!(
            output
                .contains(r#"apollo_air1_device_up{device="Bedroom",host="http://192.0.2.13"} 0"#)
        );
        for name in [
            "apollo_air1_co2_ppm{",
            "apollo_air1_pm2_5_ugm3{",
            "apollo_air1_aqi{",
            "apollo_air1_aqi_pm25{",
            "apollo_air1_aqi_info{",
        ] {
            assert!(
                !output.contains(name),
                "{name} still exported for a down device"
            );
        }
    }

    #[test]
    fn sensor_missing_from_a_poll_exposes_no_stale_reading() {
        let metrics = Metrics::new().unwrap();
        let host = "http://192.0.2.13";
        metrics
            .update_device(
                host,
                &status_with("Bedroom", &[("co2", 812.0), ("sen55_temperature", 21.5)]),
            )
            .unwrap();

        metrics
            .update_device(
                host,
                &status_with("Bedroom", &[("sen55_temperature", 21.5)]),
            )
            .unwrap();

        let output = metrics.gather().unwrap();
        assert!(output.contains("apollo_air1_temperature_celsius{"));
        assert!(!output.contains("apollo_air1_co2_ppm{"));
    }

    #[test]
    fn other_device_keeps_its_readings_when_one_goes_down() {
        let metrics = Metrics::new().unwrap();
        metrics
            .update_device(
                "http://192.0.2.13",
                &status_with("Bedroom", &[("co2", 812.0)]),
            )
            .unwrap();
        metrics
            .update_device("http://192.0.2.58", &status_with("Kids", &[("co2", 555.0)]))
            .unwrap();

        metrics.mark_device_down("Bedroom", "http://192.0.2.13");

        let output = metrics.gather().unwrap();
        assert!(
            output.contains(r#"apollo_air1_co2_ppm{device="Kids",host="http://192.0.2.58"} 555"#)
        );
        assert!(!output.contains(r#"apollo_air1_co2_ppm{device="Bedroom""#));
    }

    #[test]
    fn test_device_down_marking() {
        let metrics = Metrics::new().unwrap();

        metrics.mark_device_down("Test Device", "192.168.1.100");

        let output = metrics.gather().unwrap();
        assert!(output.contains("apollo_air1_device_up"));
        assert!(output.contains(r#"device="Test Device""#));
        assert!(output.contains("} 0"));
    }

    #[test]
    fn test_aqi_calculation_integration() {
        let metrics = Metrics::new().unwrap();

        let mut sensors = HashMap::new();
        // Add PM2.5 data that should result in Moderate AQI (~68)
        sensors.insert(
            "pm__2_5_m_weight_concentration".to_string(),
            SensorValue {
                value: 20.0,
                unit: "µg/m³".to_string(),
                name: "PM2.5".to_string(),
            },
        );
        // Add PM10 data that should result in lower AQI (~28)
        sensors.insert(
            "pm__10_m_weight_concentration".to_string(),
            SensorValue {
                value: 30.0,
                unit: "µg/m³".to_string(),
                name: "PM10".to_string(),
            },
        );

        let status = ApolloStatus {
            sensors,
            device_name: "Test Device".to_string(),
        };

        metrics.update_device("192.168.1.100", &status).unwrap();

        let output = metrics.gather().unwrap();
        // Check overall AQI metric (71 with 2024 EPA breakpoints)
        assert!(output.contains("apollo_air1_aqi{"));
        assert!(output.contains("71")); // Expected AQI value with 2024 breakpoints

        // Check per-pollutant sub-AQI metrics
        assert!(output.contains("apollo_air1_aqi_pm25{"));
        assert!(output.contains("apollo_air1_aqi_pm10{"));

        // Check info metric with category labels
        assert!(output.contains("apollo_air1_aqi_info{"));
        assert!(output.contains("category=\"Moderate\""));
        assert!(output.contains("primary_pollutant=\"PM2.5\""));
    }

    #[test]
    fn test_aqi_state_cleanup() {
        let metrics = Metrics::new().unwrap();

        // First update with Good AQI
        let mut sensors = HashMap::new();
        sensors.insert(
            "pm__2_5_m_weight_concentration".to_string(),
            SensorValue {
                value: 5.0, // Good AQI (~21)
                unit: "µg/m³".to_string(),
                name: "PM2.5".to_string(),
            },
        );

        let status = ApolloStatus {
            sensors: sensors.clone(),
            device_name: "Test Device".to_string(),
        };

        metrics.update_device("192.168.1.100", &status).unwrap();

        let output = metrics.gather().unwrap();
        assert!(output.contains("category=\"Good\""));

        // Update to Moderate AQI
        sensors.insert(
            "pm__2_5_m_weight_concentration".to_string(),
            SensorValue {
                value: 20.0, // Moderate AQI (~68)
                unit: "µg/m³".to_string(),
                name: "PM2.5".to_string(),
            },
        );

        let status = ApolloStatus {
            sensors,
            device_name: "Test Device".to_string(),
        };

        metrics.update_device("192.168.1.100", &status).unwrap();

        let output = metrics.gather().unwrap();
        // Should have Moderate, should NOT have Good anymore
        assert!(output.contains("category=\"Moderate\""));
        assert!(!output.contains("category=\"Good\""));
    }
}
