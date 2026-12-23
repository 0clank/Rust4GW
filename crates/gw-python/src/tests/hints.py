"""Compares gw.pyi with the module: names, and the arguments of functions."""

import ast
import inspect
import pathlib

import gw as module


def run(gw):
    path = pathlib.Path(__file__).with_name("gw.pyi")
    tree = ast.parse(path.read_text(encoding="utf-8"))
    classes = {item.name: item for item in tree.body if isinstance(item, ast.ClassDef)}
    compare(tree, module, classes)


def compare(hints, real, classes, where="gw"):
    hinted = set()
    for item in hints.body:
        if isinstance(item, ast.ClassDef) and not item.name.startswith("_"):
            hinted.add(item.name)
            bases = [base.id for base in item.bases]
            is_error = any(base.__name__ in ("Error", "RunOver") for base in getattr(real, item.name).__mro__)
            if is_error:
                assert bases == [getattr(real, item.name).__base__.__name__], item.name
            else:
                compare(item, getattr(real, item.name), classes, f"{where}.{item.name}")
        elif isinstance(item, ast.AnnAssign):
            hinted.add(item.target.id)
            # A part of the module, such as `move: _Move`
            part = getattr(item.annotation, "id", "")
            if part.startswith("_"):
                compare(classes[part], getattr(real, item.target.id), classes, f"{where}.{item.target.id}")
        elif isinstance(item, ast.FunctionDef) and not item.name.startswith("_"):
            hinted.add(item.name)
            there = getattr(real, item.name)
            if callable(there):
                compare_arguments(item, there, f"{where}.{item.name}")
    names = {name for name in dir(real) if not name.startswith("_")}
    assert hinted == names, f"{where}: {hinted ^ names}"


def compare_arguments(hint, real, where):
    known = list(inspect.signature(real).parameters.values())
    has_options = any(one.kind == one.VAR_KEYWORD for one in known)
    known = [one.name for one in known if one.kind != one.VAR_KEYWORD and one.name != "self"]
    hinted = [one.arg for one in hint.args.args if one.arg != "self"]
    assert hinted == known, f"{where}: {hinted} is not {known}"
    # The options for fights are only checked when they are used
    assert bool(hint.args.kwonlyargs) == has_options, where
