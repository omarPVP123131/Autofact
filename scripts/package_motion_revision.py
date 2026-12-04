#!/usr/bin/env python3
"""Package the measured motion-only revision into temporary upload staging.
Requires completed Linux/Wine state and genuinely-new-game pilots on exact builds.
This script does not upload or delete files; verify remote receipts before cleanup.
"""
from pathlib import Path
import argparse,base64,hashlib,html,io,json,re,statistics,zipfile
from PIL import Image
from motion_report_html import document_start, document_end
R=Path(__file__).resolve().parents[1]
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def load(p):return json.loads(p.read_text())
def record(p):return {'name':p.name,'bytes':p.stat().st_size,'md5':hashlib.md5(p.read_bytes()).hexdigest(),'sha256':sha(p)}
def zip_write(p,members):
 members=dict(members);members['SHA256SUMS.txt']=''.join(hashlib.sha256(b).hexdigest()+'  '+n+'\n'for n,b in sorted(members.items())).encode()
 with zipfile.ZipFile(p,'w',zipfile.ZIP_DEFLATED,compresslevel=6)as z:
  for n,b in sorted(members.items()):z.writestr(n,b)
 with zipfile.ZipFile(p)as z:
  assert z.testzip()is None
  for line in z.read('SHA256SUMS.txt').decode().splitlines():
   h,n=line.split('  ',1);assert hashlib.sha256(z.read(n)).hexdigest()==h
 return record(p)
def main():
 a=argparse.ArgumentParser(description=__doc__);a.add_argument('--work',type=Path,required=True);a.add_argument('--output',type=Path,required=True);args=a.parse_args();w=args.work.resolve();out=args.output.resolve();out.mkdir(parents=True,exist_ok=True);assert not any(out.iterdir())
 bins={'linux':R/'target/release/autofact','wine':R/'target/x86_64-pc-windows-gnu/release/autofact.exe'};hashes={k:sha(p)for k,p in bins.items()}
 checks={}
 for group in ['estados','partida']:
  for platform in bins:
   p=w/f'{group}-{platform}'/'resultados.json';result=load(p);assert result['passed']and result['binary_sha256']==hashes[platform];checks[f'{group}-{platform}']={'checks':len(result['checks']),'binary_sha256':hashes[platform]}
 for platform in ['linux','wine']:
  text=(w/f'tests-{platform}.log').read_text();assert 'test result: FAILED'not in text
  counts=[int(v)for v in re.findall(r'test result: ok\. (\d+) passed',text)];assert counts
  checks[f'rust-{platform}']={'passed':sum(counts),'ignored_profile':1}
 bm=load(w/'benchmark-marcha-30s/resultados.json');assert all(r['binary_sha256']==hashes['linux']for r in bm['runs']if r['build']=='after');assert all(r['binary_sha256']==sha(w/'autofact-flujo4-original')for r in bm['runs']if r['build']=='before')
 base=load(w/'alpha13-estado.json')['source_sha256'];assert all(sha(R/p)==h for p,h in base.items()if p.startswith('crates/autofact-core/'))
 profiles={p.name:re.findall(r'MOTION_CPU_PROFILE[^\n]+',p.read_text())for p in sorted(w.glob('perfil-*.log'))}
 state={'stage':'flujo4-r1; experimental, NOT alpha14','change':'Presentation history: lazy topology for empty belts and known ingress; no World/core mutation. Two differential regression tests and opt-in isolated CPU profile. Longer optional benchmark windows; regenerate resize helper in release.','binary_sha256':hashes,'checks':checks,'benchmark':bm,'cpu_profiles':profiles,'limits':['Benchmark reference is delivered flujo4, NOT the pre-flujo4 reference; do not claim the former -6.5% regression is closed.','CPU microprofile is not GPU/frame-time certification; single before observation, three after observations.','Large per-sample drift/variability; no statistical proof of FPS improvement from six samples.','No fully continuous machine handoff implementation in this revision.','Windows under Wine/Mesa only; not physical hardware certification.'],'code_sha256':{p.relative_to(R).as_posix():sha(p)for p in sorted((R/'crates').rglob('*'))if p.is_file()and p.suffix in ['.rs','.glsl','.toml']}}
 (w/'ESTADO_R1.json').write_text(json.dumps(state,ensure_ascii=False,indent=2)+'\n')
 before=bm['medians_observed_fps']['before'];after=bm['medians_observed_fps']['after'];delta=bm['relative_median_percent']
 summary=f'''# Autofact · flujo4-r1 · experimental, NO alpha14

Se hizo más barato el historial de presentación: no consulta vecinos en cintas previamente vacías ni calcula una entrada que ya conoce. Se conserva la muestra vacía para no duplicar una llegada. Dos pruebas diferenciales verifican muestras equivalentes al algoritmo anterior en mezclas, bloqueo, rotación, pausa y llegadas. Sin cambios al core, recetas, economía ni edificios.

## Resultado
Pruebas Rust: {checks['rust-linux']['passed']} Linux / {checks['rust-wine']['passed']} Wine, más un microperfil opt-in fuera del gate normal. Estados: {checks['estados-linux']['checks']} Linux / {checks['estados-wine']['checks']} Wine. Partida nueva real hasta primera cadena y ampliación: {checks['partida-linux']['checks']} Linux / {checks['partida-wine']['checks']} Wine, ambas sobre los binarios exactos de esta entrega. No importa fixtures para la progresión, no regala materiales. La pausa/estados sí usa fixtures públicos aislados.

CPU local orientativa: historial de 2000 cintas vacías 260.5 µs/tick antes frente a alrededor de 79.4 µs después. No se traduce a un porcentaje de FPS. Una observación antes y tres después, sin prueba de significación estadística; datos crudos conservados.

Comparación de ventana real en marcha, seis ventanas alternadas de 30 s, mismo demo/cámara/viewport y observación básica: candidata flujo4 anterior {before:.4f} fps → revisión {after:.4f} fps de mediana ({delta:+.2f}%). Hay variabilidad y descenso entre muestras; seis ventanas no prueban una mejora estadísticamente significativa. No es una comparación nueva contra la referencia pre-flujo4. **La caída histórica de aproximadamente 6.5% sigue abierta; no se declara solucionada.** Pausa global y efectos de geometría no son idénticos entre versiones. No es GPU física, Windows físico ni prueba de latencia.

## Probar sin tocar partidas estables
Extraer el ZIP en una carpeta NUEVA y ejecutar `Iniciar-candidata.cmd`; usa `partidas-candidata` junto al EXE. No abrir directamente el EXE para esta prueba ni copiar el único save del jugador. CPU es diagnóstico 2D, no el acabado 3D.

## Sigue pendiente
Medición de las etapas gráficas en marcha y traspasos totalmente continuos de máquina. No se promueve a estable. Alpha13 y sus entregas remotas no se modificaron.

## Higiene del espacio
Fuentes locales y recursos de compilación; informes, capturas, binarios y resultados en Drive. Subir → verificar tamaño/MD5 mediante lectura independiente → borrar copia local. Ver MANTENIMIENTO.md para el histórico, tres archivos ZIP independientes y hashes.
'''
 (out/'REVISION_FLUJO4_R1.md').write_text(summary)
 body=document_start(before,after,delta,checks)
 for d,n,caption in [('partida-linux','04-ampliacion.png','Linux: ampliación construida desde cero con costes reales, ejecutable final.'),('partida-wine','09-noche-150.png','Windows/Wine: noche al 150%, ejecutable final.')]:
  p=w/d/n
  if not p.exists():continue
  im=Image.open(p).convert('RGB');im.thumbnail((1040,780));b=io.BytesIO();im.save(b,format='JPEG',quality=83)
  body+='<figure><img src="data:image/jpeg;base64,'+base64.b64encode(b.getvalue()).decode()+'"><figcaption>'+html.escape(caption)+'</figcaption></figure>'
 body+='</section><section aria-label="Registros técnicos"><details><summary>Microperfil CPU · registro original</summary><pre>'+html.escape(json.dumps(profiles,ensure_ascii=False,indent=2))+'</pre></details>'+document_end()
 (out/'REVISION_FLUJO4_R1.html').write_text(body)
 launcher='@echo off\r\nsetlocal\r\ncd /d "%~dp0"\r\nset "AUTOFACT_DATA_DIR=%~dp0partidas-candidata"\r\n"%~dp0Autofact-experimental.exe" %*\r\n'
 members={'Autofact-experimental.exe':bins['wine'].read_bytes(),'Iniciar-candidata.cmd':launcher.encode(),'Iniciar-diagnostico-CPU.cmd':launcher.replace(' %*',' --cpu %*').encode(),'LEEME.md':summary.encode(),'REVISION_FLUJO4_R1.html':body.encode(),'ESTADO_R1.json':(w/'ESTADO_R1.json').read_bytes()}
 for p in R.rglob('*LICENSE*'):
  if p.is_file()and'target'not in p.parts:members['licencias/'+p.relative_to(R).as_posix()]=p.read_bytes()
 candidate=zip_write(out/'autofact-candidata-flujo4-r1-windows-x86_64.zip',members)
 source={}
 for p in sorted(R.rglob('*')):
  if p.is_file()and not any(x in p.relative_to(R).parts for x in ['target','.git','__pycache__']):source['autofact/'+p.relative_to(R).as_posix()]=p.read_bytes()
 source_record=zip_write(out/'autofact-flujo4-r1-fuentes.zip',source)
 # Preserve exact binaries, raw native screenshots/recordings, all logs (including
 # the missing-helper test attempt), saves and benchmark inputs in one archive.
 evidence={p.relative_to(w).as_posix():p.read_bytes()for p in sorted(w.rglob('*'))if p.is_file()}
 evidence['binarios/autofact-linux']=bins['linux'].read_bytes();evidence['binarios/autofact-windows.exe']=bins['wine'].read_bytes()
 ev=zip_write(out/'autofact-flujo4-r1-evidencia.zip',evidence)
 records=[candidate,source_record,ev,record(out/'REVISION_FLUJO4_R1.html'),record(out/'REVISION_FLUJO4_R1.md')]
 # When necessary, split only the large evidence ZIP, not source or candidate.
 if ev['bytes']>100_000_000:
  p=out/ev['name'];parts=[]
  with p.open('rb')as f:
   i=1
   while b:=f.read(80_000_000):
    q=out/(p.name+f'.part{i:02d}');q.write_bytes(b);parts.append(record(q));i+=1
  h=hashlib.sha256()
  for part in parts:h.update((out/part['name']).read_bytes())
  assert h.hexdigest()==ev['sha256'];records.remove(ev);records+=parts
 (out/'PAQUETES.json').write_text(json.dumps({'upload_files':records,'whole_evidence_archive':ev,'state':state},ensure_ascii=False,indent=2)+'\n');print(json.dumps(records,indent=2))
if __name__=='__main__':main()
