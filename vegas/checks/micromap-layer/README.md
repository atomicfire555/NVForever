# A stand-in for opacity micromaps

`engine/nvforever/src/vegas_ray_maps.rs` uses `VK_EXT_opacity_micromap`, which only some cards have and
Mesa's software Vulkan (lavapipe) does not. This Vulkan layer lets lavapipe seem to have it: it takes the
extension's calls, keeps them from the driver, and once a build is done reads its input back and says what
is wrong with it. Rays are traced as if there were no micromaps, so it shows that the calls and the data
are right and nothing breaks, not that a card is faster or reads them alike.

Linux, with the Vulkan headers and, to have the calls checked as well, `vulkan-validationlayers`:

```
mkdir -p /tmp/nvf-micromap-layer
gcc -O1 -shared -fPIC -fvisibility=hidden -o /tmp/nvf-micromap-layer/layer.so layer.c
cp VkLayer_nvf_micromap.json /tmp/nvf-micromap-layer/
cd ../../../engine
export VK_ADD_LAYER_PATH=/tmp/nvf-micromap-layer
export VK_INSTANCE_LAYERS=VK_LAYER_KHRONOS_validation:VK_LAYER_NVF_micromap
VEGAS_MICROMAPS=1 cargo test --locked -p nvforever --lib vegas_gpu_micromaps -- --include-ignored --nocapture
```

Each device ends with a line that counts micromaps, builds and faults; there have to be 0 faults.
