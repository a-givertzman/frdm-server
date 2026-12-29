# frdm-tools

Fiber Rope Defects Monitoring

Web page: <https://sa-lab.dev/projects-frdm.html#project__overview>

## Lens

[LUCID Vision Labs](https://thinklucid.com/category/lenses-lens-tubes/)
[Optical calculations](https://www.vision-doctor.com/en/service-en/sen-t5/optical-calculations.html)
[Calculating the depth of field (DOF)](https://www.vision-doctor.com/en/service-en/sen-t5/optical-calculations/calculation-depth-of-field.html)


**Lens test on working distance 200 mm**

Lens focal length | Image width  | Image height | Field depth    | Image deformation
------------------| ----------:  | ----------: | -------------: | ------------------:
4 mm              | 400...500 mm |      -      |  100..150 mm   |  approx 10..30 px
12 mm             |     150.5 mm |      -      |      45.0 mm   |  approx 2..5 px
16 mm             |     110.9 mm |      -      |      20.0 mm   |  approx 1..2 px
25 mm             |      60.9 mm |      -      |       1.0 mm   |  approx < 1 px

## Installation

- Based on the [Rust OpenCV lib](https://github.com/twistedfall/opencv-rust?tab=readme-ov-file)

   Install using [README instruction](https://github.com/twistedfall/opencv-rust/blob/master/INSTALL.md) (Recommended)

   Or execute in terminal
   ```bash
   sudo apt install libopencv-dev clang libclang-dev
    ```

- Uses Arena SDK for Linux (linked directly through the C API; OpenCV is used for image processing only)
    - **Important:** Be sure the MTU for the ethernet interface used by the camera is set to 9000 bytes
    - **Important:** Also follow [this instruction](src/infrostructure/arena/readme.md) to properly setup the network interface
    - Download Arena SDK v0.1.95 or later from [Downloads](https://thinklucid.com/downloads-hub/) (for Ubuntu)
    - Execute the install script with the path to the Arena SDK downloaded archive and project root
        ```bash
        src/infrostructure/arena/install.sh "path/ArenaSDK_v0.1.95_Linux_x64.tar.gz" ./
        ```

    - [Original instructions](https://support.thinklucid.com/using-opencv-with-arena-sdk-on-linux/) - **Not recommended**


- Discover the camera MAC and IP address

    - Use the Arena SDK utility: it lists discovered devices with index, MAC, IP, subnet mask,
      gateway and current IP configuration (DHCP / Persistent / LLA)

    ```bash
    echo | /usr/lib/arena-sdk/Utilities/IpConfigUtility /list
    ```

    Example output:

    ```text
    [index] MAC             IP              SUBNET          GATEWAY         IP CONFIG

    [0]     1C0FAF90A171    169.254.114.161 255.255.0.0     0.0.0.0         DHCP= 0 Persistent Ip= 0 LLA = 1
    ```

    - Alternative: passive ARP listening with [netdiscover](https://github.com/alexxy/netdiscover)

    - Use it in passive listening mode and detect incoming ARP announcements (using the -p switch)
    ```bash
    sudo netdiscover -p
    ```
    
    - Reconnect the camera to the network and it will receive a new IP
    ```bash
    Currently scanning: (passive)   |   Screen View: Unique Hosts

    5 Captured ARP Req/Rep packets, from 2 hosts.   Total size: 300
    _____________________________________________________________________________
    IP            At MAC Address     Count     Len  MAC Vendor / Hostname      
    -----------------------------------------------------------------------------
    0.0.0.0         1c:0f:af:90:a1:71      3     180  Lucid Vision Labs
    169.254.114.161 1c:0f:af:90:a1:71      2     120  Lucid Vision Labs
    ```
    - After a few seconds the camera MAC is `1c:0f:af:90:a1:71` and IP is `169.254.114.161`

- Run the application

    Currently the crate has no binary target: the entry point is the `complex_test::main` test
    (`src/test/complex/complex_test.rs`), where the frame source (`Source::Path` / `Source::Camera`)
    and the processing mode (`Target`) are selected in the code.

    ```bash
    cargo test --release complex_test::main -- --nocapture
    ```

    `-- --nocapture` is required to see the logs: without it libtest hides the output of a successful test.

## Camera selection

The camera is selected in `config.yaml` in the following priority order:

1. `mac` — MAC address, preferred method
   - case-insensitive, separators `:` and `-` are optional: `1c:0f:af:90:a1:71`, `1C-0F-AF-90-A1-71` and `1c0faf90a171` are equivalent
   - preferred because it does not depend on the enumeration order and IP configuration (LLA / DHCP / persistent)
2. `address` — IP address, alternative method (IPv4 only, without port, exact string match)
3. `index` — device index in the discovery order (0-based), fallback for initial setup and debugging

Only the first specified selector is used: if it matches no device, the lower priority selectors are not tried.
The device list is re-discovered every second, so a camera connected later will be picked up.

Example (`config.yaml`):

```yaml
service Camera Camera1:
    fps: Max
    resolution:
        width: 1200
        height: 800

    # Camera selection, priority: mac -> address -> index
    mac: 1c:0f:af:90:a1:71      # Preferred: camera MAC address
    # address: 169.254.114.161  # Alternative: camera IP address
    # index: 0                  # Fallback: device index in discovery order

    pixel-format: BayerRG8
    exposure:
        auto: Off
        time: 26000
    auto-packet-size: true
    channel-packet-size: Max
    resend-packet: true
```

Fields `fps`, `resolution`, `pixel-format`, `exposure`, `auto-packet-size`, `channel-packet-size` and `resend-packet` are mandatory.
At least one of `mac`, `address` or `index` must be specified.

To get the camera MAC address:

```bash
echo | /usr/lib/arena-sdk/Utilities/IpConfigUtility /list
```

To assign a persistent IP address (optional, not required for MAC selection):

```bash
echo | /usr/lib/arena-sdk/Utilities/IpConfigUtility /persist \
    -m 0x1C0FAF90A171 -a 169.254.114.161 -s 255.255.0.0 -g 0.0.0.0
```

The persistent IP is applied after the camera reboot.

## Regenerate bindings

```bash
bindgen src/infrostructure/arena/wrappers.h -o src/infrostructure/arena/bindings.rs -- "-Ilucid_arena_sdk_include_path"
```

## Algorithm descriptions

First frame is passed into the `FastScan` algorithm, which very fast (15..17ms for 1936 x 1464 image) will find rope contours and analyze them.
If some defects are detected, then already prepared in the `FastScan` normalized gray scale image passed into the `FineScan` algorithm.
`FineScan` is more expensive in calculations (200..300ms) but much more precise in rope contours detection.
Finally we have an array of rope defect if found in the frame.

### FastScan Algorithm

#### Contour detection algorithms optimized for speed, tradeoff in result quality

- Convert into gray scale
- Apply autogamma
- First way (execute in the separate thread)
   - Find contours based on the sharpness (sobel gradient or laplacian)
- Second way (execute in the separate thread)
   - Find contours based on the moving object (difference of the same pixel between the current and previous frame)
- Union contours of two ways using bitwise/add_weighted operation

### FineScan Algorithm

#### Basic features

Contour detection algorithms optimized for quality, tradeoff in speed

- Gray scale image expected from `context.normalized.gray`
- First way (execute in the separate thread)
   - Threshold based on the sharpness (sobel gradient or laplacian)
   - Find contours (polylines) around white (using threshold) areas
   - Compose nearby areas by distance between them
   - Find biggest area
   - Make a convex hull around found biggest area
   - Store convex hull to be used by future steps
- Second way (execute in the separate thread)
   - Find contours based on the moving object (difference of the same pixel between the current and previous frame)
- Union contours of two ways using bitwise/add_weighted operation
- Crop outside convex hull
