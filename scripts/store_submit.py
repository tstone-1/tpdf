#!/usr/bin/env python3
"""Submit a tpdf release to the Microsoft Store through the submission API for EXE apps.

    python3 scripts/store_submit.py status
    python3 scripts/store_submit.py submit --url <versioned installer URL> --sha256 <hex>

`status` changes nothing: it prints the draft's package URL, whether the draft is
ready, and the id of a submission still in review. `submit` checks the URL first,
then sets it on the one x64 package, commits the packages, waits until Partner
Center has fetched the installer, creates the submission and prints its first
publishing status. Review takes up to three business days; `status` shows it.

WHY THIS EXISTS. Partner Center was a web form until 26.12.0, the one release step
that needed a browser and its owner's sign-in. The API (Microsoft's *Store
submission API for MSI or EXE app*, base `https://api.store.microsoft.com`) takes
a client-credentials token from an Entra ID application that has the Manager role
in the Partner Center account.

THE URL CHECK. The Store fetches the installer itself and rejects a redirect, so
the URL must answer 200 directly and serve the signed release asset. `submit`
streams it with redirects refused and compares its SHA-256 with `--sha256`, the
GitHub digest of `tpdf_<version>_store-x64-setup.exe`, before anything changes in
Partner Center. A submission already in review is refused too: the API allows one.

CONFIGURATION, all from the environment, none of it in the repository:
  TPDF_STORE_TENANT   Entra tenant id      TPDF_STORE_CLIENT   application (client) id
  TPDF_STORE_SELLER   Partner Center seller id
  TPDF_STORE_PRODUCT  the app's Partner Center id (the Store id works too)
  TPDF_STORE_SECRET   the application's client secret

Exit codes: 0 done, 1 a check or the API refused, 2 the run could not start.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

API = "https://api.store.microsoft.com"
ENV = (
    "TPDF_STORE_TENANT",
    "TPDF_STORE_CLIENT",
    "TPDF_STORE_SELLER",
    "TPDF_STORE_PRODUCT",
    "TPDF_STORE_SECRET",
)


class Refused(Exception):
    pass


class Store:
    def __init__(self, env: dict[str, str]) -> None:
        body = urllib.parse.urlencode(
            {
                "grant_type": "client_credentials",
                "client_id": env["TPDF_STORE_CLIENT"],
                "client_secret": env["TPDF_STORE_SECRET"],
                "scope": f"{API}/.default",
            }
        ).encode()
        url = f"https://login.microsoftonline.com/{env['TPDF_STORE_TENANT']}/oauth2/v2.0/token"
        try:
            with urllib.request.urlopen(url, body, timeout=60) as r:
                self.token = json.load(r)["access_token"]
        except urllib.error.HTTPError as e:
            # The error body names the problem (an expired secret, a wrong tenant)
            # and never echoes the secret.
            raise Refused(
                f"token request refused: HTTP {e.code} {e.read().decode(errors='replace')[:300]}"
            )
        self.seller = env["TPDF_STORE_SELLER"]
        self.product = env["TPDF_STORE_PRODUCT"]

    def call(self, method: str, path: str, body: object | None = None) -> dict:
        data = None if body is None else json.dumps(body).encode()
        req = urllib.request.Request(
            f"{API}/submission/v1/product/{self.product}{path}",
            data=data,
            method=method,
            headers={
                "Authorization": f"Bearer {self.token}",
                "X-Seller-Account-Id": self.seller,
                "Content-Type": "application/json",
            },
        )
        try:
            with urllib.request.urlopen(req, timeout=120) as r:
                answer = json.load(r)
        except urllib.error.HTTPError as e:
            raise Refused(
                f"{method} {path}: HTTP {e.code} {e.read().decode(errors='replace')[:500]}"
            )
        if not answer.get("isSuccess", False):
            raise Refused(f"{method} {path}: {json.dumps(answer.get('errors'))[:500]}")
        return answer.get("responseData") or {}

    def draft(self) -> dict:
        return self.call("GET", "/status")


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


def check_url(url: str, sha256: str) -> None:
    opener = urllib.request.build_opener(NoRedirect())
    digest = hashlib.sha256()
    try:
        with opener.open(url, timeout=300) as r:
            if r.status != 200 or r.geturl() != url:
                raise Refused(f"{url} answered {r.status} at {r.geturl()}, not 200 directly")
            size = 0
            while chunk := r.read(1 << 20):
                digest.update(chunk)
                size += len(chunk)
    except urllib.error.HTTPError as e:
        raise Refused(f"{url} answered HTTP {e.code}; the Store needs 200 without a redirect")
    if digest.hexdigest() != sha256.lower():
        raise Refused(
            f"{url} serves SHA-256 {digest.hexdigest()}, the release asset is {sha256.lower()}"
        )
    print(f"[OK] {url}: HTTP 200 directly, {size:,} bytes, SHA-256 matches the release asset")


def status(store: Store) -> None:
    packages = store.call("GET", "/packages").get("packages", [])
    for p in packages:
        print(
            f"[..] package {p.get('packageId', '?')} {'/'.join(p.get('architectures', []))}: {p.get('packageUrl')}"
        )
    draft = store.draft()
    print(f"[..] draft ready: {draft.get('isReady')}")
    ongoing = draft.get("ongoingSubmissionId")
    if ongoing:
        sub = store.call("GET", f"/submission/{ongoing}/status")
        print(
            f"[..] submission {ongoing}: {sub.get('publishingStatus')}"
            f"{' (failed, will not be retried)' if sub.get('hasFailed') else ''}"
        )
    else:
        print("[..] no submission in progress")


def submit(store: Store, url: str, sha256: str) -> None:
    check_url(url, sha256)
    ongoing = store.draft().get("ongoingSubmissionId")
    if ongoing:
        raise Refused(f"submission {ongoing} is still in progress; the API allows one at a time")
    packages = store.call("GET", "/packages").get("packages", [])
    x64 = [p for p in packages if p.get("architectures") == ["X64"]]
    if len(packages) != 1 or len(x64) != 1:
        raise Refused(
            f"expected one x64 package, found {[p.get('architectures') for p in packages]}"
        )
    package = x64[0]
    if package.get("packageUrl") == url:
        print(f"[OK] the package already points at {url}")
    else:
        store.call("PATCH", f"/packages/{package['packageId']}", {"packageUrl": url})
        print(f"[OK] package {package['packageId']} now points at {url}")
    try:
        store.call("POST", "/packages/commit")
    except (TimeoutError, urllib.error.URLError) as e:
        # 26.12.4: this call timed out after 120 s on our side while Partner Center went
        # on with the commit, and the run died between the package change and the
        # submission, leaving a state `post_publish.py --check` reads as published.
        # The readiness poll below is the real signal, so a client-side timeout falls
        # through to it. An HTTP error is a Refused from call() and still stops here.
        if isinstance(e, urllib.error.URLError) and not isinstance(e.reason, TimeoutError):
            raise Refused(f"POST /packages/commit: {e.reason}")
        print("[..] the commit call timed out on our side; waiting for the draft instead")
    deadline = time.monotonic() + 1800
    while not store.draft().get("isReady"):
        if time.monotonic() > deadline:
            raise Refused(
                "the draft did not become ready within 30 minutes (Partner Center fetches the installer)"
            )
        time.sleep(30)
    print("[OK] Partner Center fetched the installer; the draft is ready")
    created = store.call("POST", "/submit")
    submission = (
        created.get("submissionId")
        or created.get("pollingUrl", "").removesuffix("/status").rsplit("/", 1)[-1]
    )
    if not submission:
        raise Refused(f"the submit call returned no submission id: {json.dumps(created)[:300]}")
    sub = store.call("GET", f"/submission/{submission}/status")
    if sub.get("hasFailed"):
        raise Refused(f"submission {submission} failed at once: {sub.get('publishingStatus')}")
    print(
        f"[OK] submission {submission}: {sub.get('publishingStatus')}; review takes up to three business days"
    )


def main() -> int:
    parser = argparse.ArgumentParser(description=(__doc__ or "").splitlines()[0])
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser(
        "status", help="print the draft package, readiness and any submission in review"
    )
    sub = commands.add_parser("submit", help="point the x64 package at --url and submit it")
    sub.add_argument(
        "--url", required=True, help="versioned HTTPS URL of tpdf_<version>_store-x64-setup.exe"
    )
    sub.add_argument(
        "--sha256", required=True, help="SHA-256 of that release asset, from the GitHub release"
    )
    args = parser.parse_args()

    missing = [name for name in ENV if not os.environ.get(name)]
    if missing:
        print(f"[FAIL] not set: {', '.join(missing)} (see this script's docstring)")
        return 2
    try:
        store = Store({name: os.environ[name] for name in ENV})
        status(store) if args.command == "status" else submit(store, args.url, args.sha256)
    except Refused as e:
        print(f"[FAIL] {e}")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
