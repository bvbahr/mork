{
  "render": { "width": 1280, "height": 720 },
  "letterbox": [15, 18, 26],
  "fov_y_degrees": 70,
  "sky": { "colour": [150, 185, 225], "level": 15, "sun": [0.45, 0.8, 0.35] },
  "fog": { "start_m": 80, "end_m": 128 },
  "light": { "falloff": 0.8, "floor": 0.04, "occluded": 0.55, "faces": [0.8, 0.8, 0.5, 1.0, 0.65, 0.65] },
  "actor_light": { "sun": 0.9, "sky_below": 0.18, "sky_above": 0.38 },
  "camera": {
    "near_m": 0.1,
    "travel_ms": 2500,
    "viewpoints": [
      { "name": "near", "eye_m": [2, 11, -4], "target_m": [12, 4, 6], "hold_ms": 1500 },
      { "name": "far", "eye_m": [-4, 18, -4], "target_m": [16, 8, 16], "hold_ms": 1500 },
      { "name": "horizon", "eye_m": [0, 44, 24], "target_m": [128, 20, 40], "hold_ms": 1500 },
      { "name": "cave", "eye_m": [4, -31.5, -16], "target_m": [12, -32, -16], "hold_ms": 1500 }
    ]
  },
  "crosshair": { "aimed": [255, 255, 255], "unaimed": [150, 150, 150] }
}
