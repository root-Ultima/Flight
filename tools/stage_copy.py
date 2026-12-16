"""Stage executable updates atomically and retry temporary Windows sharing locks."""

import os
from pathlib import Path
import shutil
import tempfile
import time


def install(src, dst):
    dst = Path(dst)
    fd, name = tempfile.mkstemp(dir=dst.parent, prefix=".flight-", suffix=".tmp")
    os.close(fd)
    temp = Path(name)
    try:
        for attempt in range(12):
            try:
                shutil.copy2(src, temp)
                os.replace(temp, dst)
                return
            except PermissionError as error:
                if attempt == 11 or getattr(error, "winerror", None) not in (5, 32, 33):
                    raise
                time.sleep(0.5)
    finally:
        temp.unlink(missing_ok=True)
