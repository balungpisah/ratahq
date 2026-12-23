"""Runs one Python example as written. Usage: run_example.py <example.py>"""

import inspect
import os
import pathlib
import sys

from ratahq_consumer import RatahqClient


class Strict(dict):
    """Reading a field the answer does not have fails, through `get` as well."""

    def get(self, name, default=None):
        return self[name]


def strict(value):
    if isinstance(value, dict):
        return Strict({name: strict(item) for name, item in value.items()})
    return [strict(item) for item in value] if isinstance(value, list) else value


def checked(method):
    return lambda *args, **kwargs: strict(method(*args, **kwargs))


for name, method in inspect.getmembers(RatahqClient, inspect.isfunction):
    if not name.startswith("_"):
        setattr(RatahqClient, name, checked(method))

# What an integrator already has in scope. Any other free name is a NameError.
scope = {
    "__name__": "example",
    "grant_id": os.environ["GRANT_ID"],
    "period_start": 1700000000,
    "period_end": 1800000000,
}
path = pathlib.Path(sys.argv[1])
exec(compile(path.read_text(encoding="utf-8"), str(path), "exec"), scope)
