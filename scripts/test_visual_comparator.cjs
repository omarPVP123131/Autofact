/* Browser smoke test for the delivered standalone audit viewer. */
const fs=require('node:fs'),path=require('node:path'),{pathToFileURL}=require('node:url'),{chromium}=require('playwright');
(async()=>{
 const browser=await chromium.launch({headless:true,args:['--no-sandbox']});
 const page=await browser.newPage({viewport:{width:1360,height:1000}}),errors=[],checks=[];
 page.on('pageerror',e=>errors.push(String(e)));
 await page.goto(pathToFileURL(path.resolve('auditoria/comparador.html')).href);
 await page.waitForFunction(()=>document.querySelectorAll('#scenes button').length===6);
 for(let scene=0;scene<6;scene++){
  await page.locator('#scenes button').nth(scene).click();
  for(const version of ['after','previous','before']){
   await page.selectOption('#version',version);await page.click('#pair');
   await page.waitForFunction(()=>[...document.querySelectorAll('#view img')].length===2&&[...document.querySelectorAll('#view img')].every(im=>im.complete&&im.naturalWidth===1100));
   checks.push({scene,version,pair_images_loaded:true});
  }
  await page.selectOption('#version','after');await page.click('#overlay');
  await page.locator('#slider').fill('70');
  if(await page.locator('.cover').evaluate(el=>el.style.clipPath)!=='inset(0px 30% 0px 0px)'){
   const clip=await page.locator('.cover').evaluate(el=>el.style.clipPath);if(!clip.includes('30%'))throw Error('Slider failed: '+clip);
  }
  await page.click('#diff');await page.locator('#view img').click();
  if(!await page.locator('#zoom').evaluate(el=>el.open))throw Error('Original-image dialog failed');
  await page.click('#close');checks.push({scene,overlay70:true,diff:true,original_dialog:true});
 }
 const result={iteration:5,local_date:'2026-11-26',checks,page_errors:errors,passed:errors.length===0};
 fs.writeFileSync('auditoria/comparador-test.json',JSON.stringify(result,null,2)+'\n');
 await browser.close();if(errors.length)throw Error(errors.join('\n'));console.log('Comparator passed:',checks.length,'checks; six scenes × three versions, overlay, difference and originals; no page errors.');
})().catch(e=>{console.error(e);process.exit(1)});
