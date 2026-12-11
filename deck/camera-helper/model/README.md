# The camera helper's Face Landmarker bundle

`face_landmarker.task` is the browser's model (Apache-2.0), unchanged except for one equivalent op rewrite, because the
native runtime `tract` refuses one op the graph contains. The licence (`LICENSE`, Apache-2.0) and the model/runtime version
(`VERSION`) sit beside it, as RULES G3 asks.

| file | bytes | sha256 |
|---|---|---|
| the browser's copy (`viewer/static/models/face_landmarker/face_landmarker.task`) | 3,758,596 | `64184e229b263107bc2b804c6625db1341ff2bb731874b0bcc2fe6544e0bc9ff` |
| this copy | 3,333,790 | `144f108baa11417df4c3372f599d9b696b6186496794d2f2d8ad275030ac2185` |

The model is 3.7 MB and is committed (the ticket's rule is that a model over 10 MB is fetched, not committed). The helper
finds it beside its own binary, in `models/face_landmarker/`, or here; `DECK_FACE_MODEL` names another file.

## The one change

`face_blendshapes.tflite` ends with a `STRIDED_SLICE` that squeezes `[1, 52]` to `[52]` with
`StridedSliceOptions.shrink_axis_mask = 1`. `tract-tflite` 0.23 rejects every `STRIDED_SLICE` whose new/shrink axis mask is
not zero. The same squeeze is expressed as `RESHAPE [-1]`, which the graph already has the constant for: the same bytes,
the same output shape, the same coefficients. `tests/model.rs` pins the coefficients against MediaPipe's own Face
Landmarker for the same image, which is the proof the rewrite did not change the answer.

The other three members are byte-identical to the browser's:

| member | bytes | sha256 |
|---|---|---|
| `face_detector.tflite` | 229,746 | `b4578f35940bf5a1…` |
| `face_landmarks_detector.tflite` | 2,553,590 | `c7d54204ce044847…` |
| `geometry_pipeline_metadata_landmarks.binarypb` | 19,376 | `bdbcda96dfcb7da8…` |
| `face_blendshapes.tflite` (patched) | 955,312 | `144f1d965b101db1…` |

## Regenerating it

From the repository root, with Python 3 and `pip install tflite flatbuffers`:

```sh
python deck/camera-helper/tools/patch-blendshapes.py \
  viewer/static/models/face_landmarker/face_landmarker.task \
  deck/camera-helper/model/face_landmarker.task
```

The tool verifies the one op it rewrites and refuses any other graph. The browser's copy is not touched: the browser runs
the original graph in MediaPipe's runtime, which supports the squeeze.
