Status 2026-12-08: built and checked on the PC (#1117); no phone has run it yet. The plan and the limits are XR-DECK-RENDERER.md section 9. A disposable experiment: a dev page, in no build and on no reader route.

# XR-WAY-B-TEST: the deck draws, 8th Wall tracks, measured on two phones

## 1. Start it on the PC

Everything is installed and built in `C:\Development\scutoons-lanes\claude-c`. In a terminal there:

    npm run dev:lan

Leave it open until both phones are done, then stop it with Ctrl+C. It prints the PC's address (`https://192.168.1.…:4100`).
The page is that address with `/way-b` behind it. Phone and PC are in the same Wi-Fi. If the phone finds nothing, run the
firewall line it prints once, in an elevated PowerShell.

## 2. On each phone

S22: Chrome. iPhone: Safari. Charge both above half, unplug them, and turn low power mode off.

1. Open the page. The browser warns about the certificate: Advanced, then proceed (Safari: Show Details, visit this website).
2. Write the phone and its system version into the field, for example "iPhone 15, iOS 26.1". Safari does not say the model.
3. `combined` is chosen. Press **Start** and allow the camera (and motion, if asked).
4. Point it at the printed poster. A white frame lies on the poster's edge, with a cross in the middle and a yellow corner at the top left.
5. Keep the poster in view for five minutes. Move the phone as a reader would: closer, to the side, tilted, rolled. A few times, move it quickly and watch whether the frame stays on the edge.
6. At "done and kept on this phone", scroll down to the numbers.
7. Let the phone cool for a few minutes, tap `deck`, press Start, and wait five minutes. It needs no poster. Then the same with `tracking` (the poster in view; the camera picture has no frame on it).
8. Press **Copy** or **Download** and send yourself the text. Nothing leaves the phone by itself.

Short on time: `combined` on both phones decides. `deck` and `tracking` only say where the time goes when it fails.

## 3. Read the numbers

The first lines of a run say OK or OVER against the limits:

| line | passes | what it is |
|---|---|---|
| frames a second | 30 or more | frames shown over the five minutes |
| interval p95 (ms) | 33.3 or less | 95 of 100 frames came within this |
| contexts lost | 0 | the phone took a graphics context away |
| picture to pose p95 (ms) | 8 or less, `combined` only | how far the drawn camera picture is from the one the pose was computed from; one camera picture is 33 |

**Way B passes** when `combined` says OK four times on both phones, the frame does not swim on the poster in quick moves, and the page never crashed.

The lines below explain a failure:
- `newest picture to pose`: how far off it would be without keeping the last pictures.
- `poses without their picture`: poses that were dropped. Near 0 is good; many means the browser moved on before the deck took the picture.
- `camera to draw`: from the camera taking the picture to the deck drawing it. Safari may say "not measured".
- `late frames` are longer than 33.3 ms, `stalls` longer than 100 ms. The copied text also has the intervals minute by minute (`byMinute`): rising numbers mean the phone gets hot.
- `start ms`: counted from opening the page. `pressed` to `drawn on the target` is what a reader waits. Reload for a warm start.
- `backend`: webgl2 is expected on the S22; the iPhone may say webgpu. `?mode=combined&gpu=webgl2` forces WebGL2 for a second run.

The first three seconds after the first picture are not counted, and neither is time with the page hidden.
