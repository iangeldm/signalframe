"""Prepara Robust Video Matting para DirectML (ver crates/platform/src/vision.rs).

El ONNX oficial tiene `downsample_ratio` como entrada y todas las dimensiones
se llaman `height`/`width`: con formas dinámicas DirectML no puede compilar el
grafo y va operación a operación (casi 3 veces más lento y más CPU). Aquí el
ratio pasa a ser una constante (0.5) y cada dimensión tiene nombre propio
(`src_h`, `r1_w`…) para fijarlas al abrir la sesión.

Uso: python scripts/convert-rvm.py rvm_mobilenetv3_fp32.onnx resources/models/rvm_mobilenetv3_r050.onnx
(necesita `pip install onnx`; el original se descarga de
https://github.com/PeterL1n/RobustVideoMatting/releases/tag/v1.0.0)
"""
import sys

import numpy as np
import onnx
from onnx import numpy_helper

RATIO = 0.5

model = onnx.load(sys.argv[1])
graph = model.graph
ratio = next(i for i in graph.input if i.name == "downsample_ratio")
graph.input.remove(ratio)
graph.initializer.append(numpy_helper.from_array(np.array([RATIO], np.float32), "downsample_ratio"))
for value in list(graph.input) + list(graph.output):
    dims = value.type.tensor_type.shape.dim
    prefix = value.name[:2] if value.name[0] == "r" else value.name
    dims[0].dim_value = 1
    if dims[1].dim_param:
        dims[1].dim_param = f"{prefix}_c"
    dims[2].dim_param = f"{prefix}_h"
    dims[3].dim_param = f"{prefix}_w"
onnx.checker.check_model(model)
onnx.save(model, sys.argv[2])
