const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict'),{pathToFileURL}=require('node:url'),{chromium}=require('playwright');
(async()=>{
 const browser=await chromium.launch({headless:true,args:['--no-sandbox']});const page=await browser.newPage(),errors=[];page.on('pageerror',e=>errors.push(String(e)));
 await page.goto(pathToFileURL(path.resolve('auditoria-integridad/informe.html')).href);
 const count=()=>page.locator('tr.case:visible').count();assert.equal(await count(),11);
 await page.selectOption('#filter','compatible');assert.equal(await count(),3);
 await page.selectOption('#filter','protective');assert.equal(await count(),8);
 await page.selectOption('#filter','all');assert.equal(await count(),11);
 await page.locator('tr.case details summary').first().click();assert(await page.locator('tr.case details').first().getAttribute('open')!==null);
 const r=await page.evaluate(()=>({stats:[...document.querySelectorAll('.stat b')].map(e=>e.textContent),rows:document.querySelectorAll('tr.case').length,legacy_warning:document.body.textContent.includes('Un mapa antiguo sin marcas no demuestra que esté completo'),differences_warning:document.body.textContent.includes('Ocho diferencias reales, no ocho puntos de paridad'),visual_warning:document.body.textContent.includes('El gate visual estricto frente a HTML sigue fallando')}));
 assert.deepEqual(r.stats,['89','11 / 11','3','8']);assert(r.legacy_warning&&r.differences_warning&&r.visual_warning);assert.deepEqual(errors,[]);
 await browser.close();fs.writeFileSync('auditoria-integridad/visor-test.json',JSON.stringify({...r,filter_counts:[11,3,8,11],expansion_verified:true,errors,passed:true},null,2)+'\n');console.log('Integrity report viewer PASS: 11 cases, 3 compatible / 8 protective filters, expansion and warnings.');
})().catch(e=>{console.error(e);process.exit(1);});
