"""Separate offline issuer. Never distribute private material with Arithfold."""
import os
import json
import argparse
from pathlib import Path
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
from arithfold.project import encode


def generate(path: Path) -> bytes:
    key = Ed25519PrivateKey.generate()
    with os.fdopen(os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600), 'wb') as f:
        f.write(key.private_bytes_raw())
    return key.public_key().public_bytes_raw()


def sign(path: Path, body: dict) -> str:
    key = Ed25519PrivateKey.from_private_bytes(path.read_bytes())
    return encode(dict(body=body, signature=key.sign(encode(body).encode()).hex()))


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('key', type=Path)
    parser.add_argument('--payload', type=Path)
    args = parser.parse_args()
    print(sign(args.key, json.loads(args.payload.read_text()))
          if args.payload else generate(args.key).hex())
