/* Measure CSS line-box baselines, not screenshot offsets. Development only. */
const fs=require('node:fs'),{chromium}=require('playwright'),crypto=require('node:crypto');
(async()=>{
 const source=fs.readFileSync('crates/autofact-web/static/index.template.html');
 const browser=await chromium.launch({headless:true,args:['--no-sandbox']});const page=await browser.newPage();
 const checks=await page.evaluate(()=>{
  const family='Inter, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, system-ui, sans-serif';
  const cases=[['card title',17,600,22.1,369.6875],['card cost',11,600,15.4,463.796875],['summary title',17,600,23.8,261],['card description',12,400,19.8,404.78125],['header',23,650,26,70],['eyebrow',10,700,11,50]];
  return cases.map(([name,size,weight,lineHeight,top])=>{
   const el=document.createElement('div');el.style.cssText=`position:absolute;left:0;top:${top}px;font:${weight} ${size}px ${family};line-height:${lineHeight}px`;
   el.innerHTML='Mg<span style="display:inline-block;width:0;height:0;vertical-align:baseline"></span>';document.body.appendChild(el);
   const actual=el.lastChild.getBoundingClientRect().top;
   const cx=document.createElement('canvas').getContext('2d');cx.font=`${weight} ${size}px ${family}`;const m=cx.measureText('Mg');
   const native=Math.round(top+Math.floor((lineHeight-m.fontBoundingBoxAscent-m.fontBoundingBoxDescent)/2+m.fontBoundingBoxAscent));
   el.remove();return{name,size,weight,lineHeight,lineTop:top,domBaseline:actual,domDeviceBaseline:Math.round(actual),nativeDeviceBaseline:native,equal:Math.round(actual)===native};
  });
 });await browser.close();
 const result={iteration:5,reference:'CSS DOM inline baseline marker; not screenshot alignment or pixel-parity certification',source_sha256:crypto.createHash('sha256').update(source).digest('hex'),checks};
 fs.writeFileSync('auditoria/lineas-base.json',JSON.stringify(result,null,2)+'\n');
 if(checks.some(c=>!c.equal))throw Error('Baseline disagreement: '+JSON.stringify(checks));console.log('Six CSS/native device baselines agree, including fractional card rows.');
})().catch(e=>{console.error(e);process.exit(1)});
