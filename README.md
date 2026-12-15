## Mission: To help protect the UK economy from shortcomings in academic RTOS and PID tools.
# Natska Industrial Control Tuning — Windows 11 Edition (`egui`)

**Deterministic Signed-Integer (`i64`) Parallel Lag-Lead Closed-Loop Motor & Road-Load Simulator**

* **Author:** Natsagnyam Namkhai (Natska)
* **Contact:** `nanyam22@gmail.com` | `+44 7510 268289` (Viber)
* **Repository:** `https://github.com/Natsagnyam/custom-PID-motor-control-eGUI-windows11-version`
* **License:** MIT License (Open Source for Engineering Education & Industrial Reference)

---

![PID](/jpeg/pid.jpg)

Turn off the Smart App Control 
![Turn_off_the_SmartAppControl](/jpeg/SmartAppControl.jpg)


## 1. Quick Download & Run on Windows 11 (For Students)

No Rust toolchain or compiler is required to run the prebuilt binary:

1. Open the **[Releases](https://github.com/Natsagnyam/custom-PID-motor-control-eGUI-windows11-version/releases)** page on GitHub.
1.a. Turn off the Smart App Control 
2. Download **`natska-custom-pid-egui.exe`** (and optional `.sha256` checksum) from the latest release assets.
3. Verify the file hash in Windows PowerShell (optional):
   ```powershell
   Get-FileHash .\natska-custom-pid-egui.exe -Algorithm SHA256

```

4. Double-click `natska-custom-pid-egui.exe` or run it from PowerShell:
```powershell
.\natska-custom-pid-egui.exe

```


*(If Windows SmartScreen shows a publisher warning for a newly downloaded open-source binary, click **More info** -> **Run anyway**.)*

---

## 2. Control Theory & Discrete Integer (`i64`) Mathematics

Traditional academic PID controllers rely on floating-point integrators and differentiators that accumulate windup, quantization drift, and noise amplification in noisy industrial environments. This engine implements **British Industrial Standard Parallel Lag-Lead Control** using **pure signed 64-bit integer arithmetic (`i64`)** with zero floating-point math in the control loop.

### 2.1 Continuous-Time Transfer Functions

* **Parallel Lag Branch ($\text{TP-A}$):**

$$G_{\text{lag}}(s) = \frac{1}{1 + s T_1}$$


* **Parallel Lead Branch ($\text{TP-B}$):**

$$G_{\text{lead}}(s) = 1 - \frac{1}{1 + s T_2} = \frac{s T_2}{1 + s T_2}$$


* **Combined Parallel Lag-Lead Sum:**

$$U_3(s) = U_{\text{lag}}(s) + U_{\text{lead}}(s)$$


* **Plant / Motor Stage ($\text{TP-C}$):**

$$G_m(s) = \frac{1}{1 + s T_m}$$



### 2.2 Exact Discrete Signed-Integer (`i64`) Realization

For each discrete tick ($\Delta t = 10\text{ ms}$, $100\text{ Hz}$ base clock), a first-order lag block with integer time constant $T > 1$ updates its state using truncated signed integer division:

$$y[k] = y[k-1] + \left\lfloor \frac{x[k] - y[k-1]}{T} \right\rfloor, \qquad T \in \mathbb{Z},\; T > 1$$

* **Forward Error & Positive Saturation:**

$$e[k] = \text{Setpoint}[k] - \left( y_{\text{speed\_fb}}[k] + y_{\text{torque\_fb}}[k] \right)$$


$$u_0[k] = \max(0,\; e[k]), \qquad u_1[k] = K_1 \cdot u_0[k] \quad (K_1 > 0)$$


* **Parallel Lag & Lead Terms:**

$$\text{out}_1[k] = \text{lag}(u_1[k],\; T_1) \quad (\text{TP-A})$$


$$\text{out}_2[k] = \text{lag}(u_1[k],\; T_2)$$


$$\text{lead}[k] = u_1[k] - \text{out}_2[k] \quad (\text{TP-B})$$


$$\text{out}_3[k] = \text{out}_1[k] + \text{lead}[k]$$


* **Plant Output ($\text{TP-C}$):**

$$\text{OUTPUT}[k] = \text{lag}(\text{out}_3[k],\; T_m)$$


* **Multi-Gear Speed & Torque Feedback Loops:**

$$y_{\text{speed\_fb}}[k] = \left\lfloor \frac{\text{Speed}[k] \cdot K_3}{K_4} \right\rfloor, \qquad y_{\text{torque\_fb}}[k] = \left\lfloor \frac{\text{Torque}[k] \cdot K_2}{K_5} \right\rfloor$$



### 2.3 Reference C Implementation
Note: first output is always wrong due to the way of how it works. It requires a previous output or input. Or it requires something does not exist in first iteration. That is why it is ignorable 
```c
void lag(int64_t in1, int64_t T, int64_t *out) {
    if (T < 2) T = 2;
    *out = *out + (in1 - *out) / T;    
}
void integrator(int64_t in1, int64_t T, int64_t *out, int64_t Limit) {
    if (T < 2) T = 2;
    *out = *out + (in1 / T);    
    // Clamps out to the range [-Limit, +Limit]
    *out = (*out > Limit) ? Limit : ((*out < -Limit) ? -Limit : *out);
}
void differentiator(int64_t in1, int64_t *in2, int64_t T, int64_t *out, int64_t Limit) {
    if (T < 2) T = 2;
    *out = (in1 - *in2) / T;    // differentiator_out_new = ( in_new - in_prev) / T;    
    *in2 = in1;    
    *out = (*out > Limit) ? Limit : ((*out < -Limit) ? -Limit : *out);
}

// Parallel Lag-Lead terms (Signed Integer i64, K > 0, T > 1)
lag(in1, T1, &out1);          // Lag term (TP-A)
lag(in1, T2, &out2);          // Lead-start
sum(in1, (-1) * out2, &lead); // Lead-end (TP-B)
sum(out1, lead, &out3);       // Parallel sum
lag(out3, Tm, &OUTPUT);       // Plant output (TP-C)



/*
The  lead() doe not have natural layout but in circuitry lead  = in - lag 
like shown below:
Lead term (TP-B):
*/
lag(in1, T2, &out2);          // Lead-start
sum(in1, (-1) * out2, &lead); // Lead-end (TP-B)
```
* **The Lead term ($\text{TP-B}$):**

$$G_{\text{lead}}(s) = 1 - \frac{1}{1 + s T_2} = \frac{s T_2}{1 + s T_2}$$

---

## 3. Laboratory Test Instructions (For Students)

1. **Baseline Step Response:**
* Launch the app and observe **Auto Staircase (`25% -> 100% -> 0%`)** on **ZOOM 1: Live Staircase**.
* Compare the green trace (**Input Setpoint %**) against the coral trace (**TP-C Main Output**).


2. **Lag vs. Lead Tuning Experiment:**
* Increase **T1 (Parallel Lag > 1)** and observe slower, damped settling with reduced steady-state ripple.
* Increase **T2 (Parallel Lead > 1)** and **K1 (Forward Gain > 0)**, then inspect **ZOOM 2: 0-2.5s Overshoot (10ms)** and **ZOOM 3: 0-0.020s Full (1ms)** to measure transient overshoot and rise time.


3. **Road Load & Auto Gearbox Disturbance Test:**
* Switch **Road Load & Auto Gearbox Selector** between **Gear 1 (Steep Uphill)** and higher gears, or click **Add Disturbance** to observe real-time speed/torque feedback compensation (`K2/K5` and `K3/K4`).


4. **Automated Integer Search (`ML Auto Tune`):**
* Click **ML Auto Tune** to run coordinate integer search over $(K_1, T_1, T_2)$ and inspect the minimized loss metric in the top-left status readout.



---

## 4. Building from Source on Windows 11

### Prerequisites

* Windows 11 (x86_64)
* [Rust toolchain (`rustup` + MSVC Build Tools)](https://rustup.rs/)

### Compile & Run

```powershell
git clone [https://github.com/Natsagnyam/custom-PID-motor-control-eGUI-windows11-version.git](https://github.com/Natsagnyam/custom-PID-motor-control-eGUI-windows11-version.git)
cd custom-PID-motor-control-eGUI-windows11-version
cargo build --release
.\target\release\natska-custom-pid-egui.exe

```

*(Note: If Windows Smart App Control blocks unsigned local `build_script_build` executables with `os error 4551` during compilation, build inside an allowed local workspace or adjust Smart App Control under **Windows Security -> App & browser control**.)*
'@ | Set-Content -Path README.md -Encoding UTF8

```

---

### 2. Commit & Push `README.md` and Your Fire-Animation Update to GitHub

```powershell
git add README.md src/main.rs
git commit -m "Add comprehensive README with control theory math and Windows 11 student guide"
git push origin main

```

---

### 3. Build, Hash, and Upload the `.exe` to a GitHub Release

1. **Copy the Built .exe and Generate Its SHA256 Checksum:** 1 min.
Ensure your latest release binary is compiled, copy it to a clean staging folder (never commit `.exe` files into the Git branch itself), and generate a `.sha256` verification file:

```powershell
cargo build --release
$exePath = if ($env:CARGO_TARGET_DIR) { "$env:CARGO_TARGET_DIR\release\natska-custom-pid-egui.exe" } else { ".\target\release\natska-custom-pid-egui.exe" }
New-Item -ItemType Directory -Force -Path "$env:USERPROFILE\Desktop\win11-release" | Out-Null
Copy-Item $exePath "$env:USERPROFILE\Desktop\win11-release\natska-custom-pid-egui.exe" -Force
$hash = (Get-FileHash "$env:USERPROFILE\Desktop\win11-release\natska-custom-pid-egui.exe" -Algorithm SHA256).Hash.ToLower()
"$hash  natska-custom-pid-egui.exe" | Set-Content "$env:USERPROFILE\Desktop\win11-release\natska-custom-pid-egui.exe.sha256" -Encoding ASCII
Get-ChildItem "$env:USERPROFILE\Desktop\win11-release"

```

*Verification:* `Desktop\win11-release` contains both `natska-custom-pid-egui.exe` and `natska-custom-pid-egui.exe.sha256`.


2. **Tag the Release Version and Push the Tag:** 1 min.
Create and push an annotated Git tag (`v0.1.0-win11`):

```powershell
git tag -a v0.1.0-win11 -m "Windows 11 Release v0.1.0"
git push origin v0.1.0-win11

```

*Verification:* `git ls-remote --tags origin v0.1.0-win11` prints the tag hash on GitHub.


3. **Publish the GitHub Release with the .exe Attached:** 2 min.
Either run the GitHub CLI (`gh`) command below or upload via your browser:

* **Via GitHub CLI (`gh`):**

```powershell
gh release create v0.1.0-win11 "$env:USERPROFILE\Desktop\win11-release\natska-custom-pid-egui.exe" "$env:USERPROFILE\Desktop\win11-release\natska-custom-pid-egui.exe.sha256" --title "Natska Custom PID eGUI v0.1.0 (Windows 11)" --notes "Prebuilt Windows 11 x86_64 binary and SHA256 checksum for engineering students."

```

* **Via Browser:** Open `[https://github.com/Natsagnyam/custom-PID-motor-control-eGUI-windows11-version/releases/new](https://github.com/Natsagnyam/custom-PID-motor-control-eGUI-windows11-version/releases/new)`, pick tag **`v0.1.0-win11`**, drag both files from `Desktop\win11-release` into the binary attachment box, and click **Publish release**.
*Verification:* Opening `/releases` on your repository shows direct download links for `natska-custom-pid-egui.exe` and `natska-custom-pid-egui.exe.sha256`.


MIT License

Copyright (c) 2026 Natsagnyam Namkhai

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
