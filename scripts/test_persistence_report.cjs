const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict'),{pathToFileURL}=require('node:url'),{chromium}=require('playwright');
(async()=>{
 const browser=await chromium.launch({headless:true,args:['--no-sandbox']});const page=await browser.newPage(),errors=[];page.on('pageerror',e=>errors.push(String(e)));
 await page.goto(pathToFileURL(path.resolve('auditoria-persistencia/informe.html')).href);
 const r=await page.evaluate(()=>{
  const cases=[...document.querySelectorAll('details.case')];for(const d of cases)d.open=true;
  const rows=cases.reduce((n,d)=>n+d.querySelectorAll('tr').length-1,0);
  return{cases:cases.length,rows,conformes:document.querySelectorAll('td.ok').length,expansion:cases.every(d=>d.open),parser_warning:document.body.textContent.includes('Protección nueva; límite pendiente en mapas antiguos'),no_universal_claim:document.body.textContent.includes('Sin certificación universal'),stats:[...document.querySelectorAll('.stat b')].map(e=>e.textContent)};
 });
 assert.equal(r.cases,7);assert.equal(r.rows,30);assert.equal(r.conformes,30);assert(r.expansion&&r.parser_warning&&r.no_universal_claim);assert.deepEqual(r.stats,['7 / 30','30 / 30','89','0']);assert.deepEqual(errors,[]);
 await browser.close();fs.writeFileSync('auditoria-persistencia/visor-test.json',JSON.stringify({...r,errors,passed:true},null,2)+'\n');console.log('Persistence report viewer PASS: 7 cases, 30 rows, expansion and warnings.');
})().catch(e=>{console.error(e);process.exit(1);});
