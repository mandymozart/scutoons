#!/usr/bin/env python3
"""Rewrite the one op `tract` refuses in MediaPipe's `face_blendshapes.tflite`, and nothing else.

`face_blendshapes.tflite` ends with a `STRIDED_SLICE` that squeezes `[1, 52]` to `[52]` with
`StridedSliceOptions.shrink_axis_mask = 1`. tract-tflite 0.23 refuses every `STRIDED_SLICE` whose new/shrink axis mask is
not zero, so the helper's copy of the bundle carries the same squeeze as `RESHAPE [-1]`: the same bytes, the same output
shape, the same graph. The patcher verifies the op it rewrites and refuses anything else; it is a development tool, not
something the helper runs.

    pip install tflite flatbuffers
    python tools/patch-blendshapes.py viewer/static/models/face_landmarker/face_landmarker.task \\
        deck/camera-helper/model/face_landmarker.task

The input is the browser's committed bundle; the output is the helper's (see model/README.md for the hashes).
"""

import hashlib
import sys
import zipfile

import numpy as np
from tflite import Model, TensorType

STRIDED_SLICE = 45
RESHAPE = 22
_SHRINK = 1


def _u32(buf: bytearray, at: int) -> int:
    return int.from_bytes(buf[at : at + 4], "little")


def _put_u32(buf: bytearray, at: int, value: int) -> None:
    buf[at : at + 4] = int(value).to_bytes(4, "little")


def patch(model_bytes: bytearray) -> int:
    """Rewrite the squeeze in place; answer how many ops were changed (0 or 1)."""
    model = Model.GetRootAsModel(model_bytes, 0)
    codes = [model.OperatorCodes(i).BuiltinCode() for i in range(model.OperatorCodesLength())]
    reshape_code = codes.index(RESHAPE)
    sub = model.Subgraphs(0)
    from tflite import StridedSliceOptions

    patched = 0
    for i in range(sub.OperatorsLength()):
        op = sub.Operators(i)
        if codes[op.OpcodeIndex()] != STRIDED_SLICE:
            continue
        opts = op.BuiltinOptions()
        if opts is not None:
            options = StridedSliceOptions()
            options.Init(opts.Bytes, opts.Pos)
            if options.NewAxisMask() != 0 or options.ShrinkAxisMask() != 0:
                assert options.NewAxisMask() == 0 and options.ShrinkAxisMask() == _SHRINK, "not the one squeeze"
                # the graph has a [-1] constant, which reshapes [1, 52] to [52] exactly as the squeeze did
                shape = None
                for t in range(sub.TensorsLength()):
                    tensor = sub.Tensors(t)
                    buffer = model.Buffers(tensor.Buffer())
                    if tensor.Type() == TensorType.INT32 and buffer.DataLength() == 4:
                        data = np.frombuffer(buffer.DataAsNumpy().tobytes(), dtype=np.int32)
                        if list(data) == [-1]:
                            shape = t
                assert shape is not None, "the graph has no [-1] shape constant"
                table = op._tab
                _put_u32(model_bytes, table.Pos + table.Offset(4), reshape_code)
                # builtin_options_type -> NONE: a RESHAPE with a shape input needs no options table
                model_bytes[table.Pos + table.Offset(10)] = 0
                inputs = table.Pos + table.Offset(6) + _u32(model_bytes, table.Pos + table.Offset(6))
                assert _u32(model_bytes, inputs) == 4
                _put_u32(model_bytes, inputs, 2)
                _put_u32(model_bytes, inputs + 4, op.Inputs(0))
                _put_u32(model_bytes, inputs + 8, shape)
                patched += 1
    return patched


def main(source: str, target: str) -> None:
    with zipfile.ZipFile(source) as bundle:
        names = bundle.namelist()
        members = {name: bundle.read(name) for name in names}
    original = members["face_blendshapes.tflite"]
    patched = bytearray(original)
    count = patch(patched)
    assert count == 1, f"expected one squeeze to rewrite, patched {count}"
    members["face_blendshapes.tflite"] = bytes(patched)
    with zipfile.ZipFile(target, "w", zipfile.ZIP_DEFLATED) as bundle:
        for name in names:
            bundle.writestr(name, members[name])
    print("original face_blendshapes.tflite", hashlib.sha256(original).hexdigest())
    print("patched  face_blendshapes.tflite", hashlib.sha256(bytes(patched)).hexdigest())
    print("bundle", target, len(open(target, "rb").read()), "bytes")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
