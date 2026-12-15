"""Single-page, local document review. Never trust OCR as accounting evidence by itself."""
from io import BytesIO
from pathlib import Path
import hashlib
import os
import re
import shutil
import subprocess
import tempfile
import time
from .ingest import Batch, Mapping, normalize


def _tool(name, args, cwd, cancel):
    exe = shutil.which(name)
    if not exe:
        raise ValueError(f'Install offline prerequisite: {name}')
    command = [exe, *args]
    if os.name == 'posix' and shutil.which('prlimit'):
        command = ['prlimit','--as=805306368','--cpu=25','--fsize=33554432','--',*command]
    with tempfile.TemporaryFile(dir=cwd) as out:
        with subprocess.Popen(command,cwd=cwd,stdin=subprocess.DEVNULL,stdout=out,
                              stderr=subprocess.DEVNULL,env={**os.environ,'LC_ALL':'C','OMP_THREAD_LIMIT':'1'}) as proc:
            deadline = time.monotonic()+30
            while proc.poll() is None:
                if cancel() or time.monotonic()>deadline:
                    proc.kill()
                    raise InterruptedError('Document cancelled or timed out')
                time.sleep(0.04)
            if proc.returncode:
                raise ValueError(f'{name}: invalid, encrypted or unsupported input; check English OCR resources')
        out.seek(0)
        data=out.read(262145)
        if len(data)>262144:
            raise ValueError('Page text too large')
        return data.decode('utf-8').strip()


def extract(data:bytes, page:int, rotation=0, language='eng', cancel=lambda:False):
    from PIL import Image, ImageOps
    if not 0<len(data)<=32<<20 or language!='eng' or rotation not in (0,90,180,270):
        raise ValueError('Use English, a quarter-turn rotation and 1 byte to 32 MiB')
    if type(page)!=int or not 1<=page<=100:
        raise ValueError('Page outside 1–100')
    if cancel():raise InterruptedError('Cancelled')
    with tempfile.TemporaryDirectory() as folder:
        root=Path(folder)
        def tool(name,*args):return _tool(name,args,folder,cancel)
        text=''
        image=BytesIO(data)
        if data.startswith(b'%PDF-'):
            (root/'input.pdf').write_bytes(data)
            info=tool('pdfinfo','input.pdf')
            count=re.search(r'Pages:\s+(\d+)',info)
            if not count or not page<=int(count[1])<=100 or re.search(r'Encrypted:\s+yes',info):
                raise ValueError('Invalid page, encrypted PDF or over 100 pages')
            selected=['-f',str(page),'-l',str(page)]
            text=tool('pdftotext',*selected,'-layout','-enc','UTF-8','input.pdf','-')
            tool('pdftoppm',*selected,'-singlefile','-scale-to','2200','-png','input.pdf','page')
            image=root/'page.png'
        elif page!=1:
            raise ValueError('Images support page 1 only')
        with Image.open(image,formats=('JPEG','PNG')) as im:
            if im.width*im.height>16000000 or getattr(im,'n_frames',1)!=1:
                raise ValueError('Use a single image under 16 megapixels')
            display=ImageOps.exif_transpose(im).convert('RGB').rotate(rotation,expand=True)
            display.thumbnail((2400,2400))
            display.save(root/'review.png')
        method='text' if text else 'ocr'
        if not text:
            text=tool('tesseract','review.png','stdout','-l','eng','--psm','6')
        if not text.strip():raise ValueError('Unreadable layout: retry rotation or supply a clearer source')
        return dict(page=page,rotation=rotation,method=method,text=text,
                    fingerprint=hashlib.sha256(data).hexdigest(),preview=(root/'review.png').read_bytes())


def reviewed(name,data,page,role,day,amount,currency,reference,note):
    if role not in ('E','I') or page['fingerprint']!=hashlib.sha256(data).hexdigest():
        raise ValueError('Review the same source as expense or invoice')
    config=Mapping(role,1)
    fields=dict(date=day,amount=amount,currency=currency,ref=reference,note=note)
    number=page['page']
    evidence={k:v for k,v in page.items() if k!='preview'}
    evidence['reviewed']=fields
    return Batch(Path(name).name,data,config,[(number,*normalize(fields,config))],[],list(fields),{number:evidence})
