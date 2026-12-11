# The tracker's one fixture

`face-open.ppm` is a 256 x 256 binary PPM (P6, RGB8) used by `tests/model.rs`: the real Face Landmarker bundle reads it
and must answer the coefficients MediaPipe's own Face Landmarker answers for the same image. It is cropped from the
repository's own reference photograph `storyboards/style/refs/catpope/human/default/face-90.jpg` (x 600-1080, y 60-540,
resized to 256 x 256 with bicubic resampling) – a face turned to its left with its mouth open, so `jawOpen`,
`eyeSquintLeft` and `browDownLeft` are all non-zero and a wrong order, crop or scale cannot pass by accident.

A PPM keeps the test free of an image decoder: the file is the frame's bytes, and the test's reader is ten lines. If the
fixture has to change, change the reference numbers in the test from a fresh MediaPipe run on the same image, and say in
the test why.
