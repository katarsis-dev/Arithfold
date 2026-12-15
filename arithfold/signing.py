import hashlib
import json
import re
from pathlib import Path
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey
from cryptography.exceptions import InvalidSignature
from .project import encode

# Historical synthetic update verification only.
RELEASE_PUBLIC = bytes.fromhex('a0f4326bfd109d510bdb4070d18d883aaea2ea1053341f98f7de1e3aed3f9840')


def verify(document: str, public: bytes | None, artifact: Path) -> dict:
    if not public:
        raise ValueError('Development build: owner key not configured')
    if len(document) > 16384:
        raise ValueError('Document too large')
    try:
        envelope = json.loads(document)
        body = envelope['body']
        Ed25519PublicKey.from_public_bytes(public).verify(
            bytes.fromhex(envelope['signature']), encode(body).encode())
        if not isinstance(body, dict) or body.get('product') != 'Arithfold':
            raise ValueError('Wrong product')
        version = body.get('version', '')
        if body.get('kind') != 'release' or type(body.get('schema')) != int or body['schema'] not in (1, 2) or not re.fullmatch(r'1\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)', version) or version == '1.0.0':
            raise ValueError('Incompatible release')
        with artifact.open('rb') as f:
            if hashlib.file_digest(f, 'sha256').hexdigest() != body.get('sha256'):
                raise ValueError('Artifact digest mismatch')
        return body
    except (InvalidSignature, TypeError, KeyError) as e:
        raise ValueError('Invalid signature or format') from e

