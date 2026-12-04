/* Validate the standalone functional report viewer, independently of game replay. */
const fs=require('node:fs'),{pathToFileURL}=require('node:url'),path=require('node:path'),{chromium}=require('playwright');
(async()=>{
 const root=path.resolve('auditoria-funcional'),r=JSON.parse(fs.readFileSync(path.join(root,'resultados.json')));
 const b=await chromium.launch({args:['--no-sandbox']}),p=await b.newPage(),errors=[];p.on('pageerror',e=>errors.push(String(e)));
 await p.goto(pathToFileURL(path.join(root,'informe.html')).href);
 const counts=await p.evaluate(()=>({cases:document.querySelectorAll('.case').length,rows:document.querySelectorAll('tbody tr[class]').length,conformes:document.querySelectorAll('tr.ok').length,divergentes:document.querySelectorAll('tr.bad').length,no_ejercitados:document.querySelectorAll('tr.skip').length}));
 const expected={cases:r.cases,rows:r.checkpoints,conformes:r.passed,divergentes:r.failed,no_ejercitados:r.not_exercised};if(JSON.stringify(counts)!==JSON.stringify(expected))throw Error(JSON.stringify({counts,expected}));
 await p.selectOption('#filter','bad');const failing=await p.locator('.case:visible').count();
 await p.selectOption('#filter','skip');const skipped=await p.locator('.case:visible').count();
 const failCases=new Set(r.rows.filter(x=>!x.pass&&!x.not_exercised).map(x=>x.case)).size,skipCases=new Set(r.rows.filter(x=>x.not_exercised).map(x=>x.case)).size;
 if(failing!==failCases||skipped!==skipCases||errors.length)throw Error('Viewer filter or JS failure');
 await p.selectOption('#filter','all');await p.locator('.case summary').first().click();
 if(!await p.locator('.case').first().evaluate(el=>el.open))throw Error('Scenario expansion failed');
 fs.writeFileSync(path.join(root,'visor-test.json'),JSON.stringify({counts,scenarios_with_divergences:failing,scenarios_with_unexercised_actions:skipped,expansion_verified:true,page_errors:errors,passed:true},null,2)+'\n');await b.close();
 console.log('Functional report viewer passed: counts, filters, expansion and no JS errors.');
})().catch(e=>{console.error(e);process.exit(1)});
