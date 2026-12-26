"""Fetches one file, asking again when the transfer was interrupted.

Shared by the scripts that download a pinned file: `build_pdfium.py`,
`fetch_pdfium.py` and `fetch_tessdata.py`. Each checks the digest itself, after
this returns, so a complete file with the wrong bytes is never asked for again.
"""

import http.client
import shutil
import ssl
import time
import urllib.error
import urllib.request

ATTEMPTS = 3
#: Statuses that say "not now". Any other, 404 included, answers the same again.
RETRIED_STATUS = (429, 502, 503, 504)


def interrupted(error):
    """Whether a download failed in transit, so that another attempt can succeed."""
    if isinstance(error, urllib.error.HTTPError):
        return error.code in RETRIED_STATUS
    # urlopen wraps a failure to connect in URLError; a later one arrives as it is.
    cause = error.reason if isinstance(error, urllib.error.URLError) else error
    return isinstance(
        cause, (ConnectionError, TimeoutError, ssl.SSLEOFError, http.client.IncompleteRead)
    )


def fetch(url, dest):
    """Writes `url` to `dest`, each attempt from an empty file; raises the last failure."""
    for attempt in range(1, ATTEMPTS + 1):
        try:
            with urllib.request.urlopen(url, timeout=120) as response, dest.open("wb") as out:
                shutil.copyfileobj(response, out)
                # A body that ends early is an ordinary end of file to copyfileobj.
                # Unnoticed, it would reach the digest check, which is not retried.
                size = response.headers.get("Content-Length")
                if size is not None and out.tell() != int(size):
                    raise ConnectionError(f"body ended after {out.tell()} of {size} bytes")
            return
        except (OSError, http.client.IncompleteRead) as error:
            if attempt == ATTEMPTS or not interrupted(error):
                raise
            # !a: Windows words a socket error in the system language.
            print(
                f"[WARN] {dest.name}: attempt {attempt} of {ATTEMPTS} failed, retrying: {error!a}",
                flush=True,
            )
            time.sleep(2**attempt)
