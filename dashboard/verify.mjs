// Optional development check. Node 22 and Google Chrome, no npm packages.
import {spawn} from 'node:child_process';
import {mkdtempSync,readFileSync,existsSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import {setTimeout as sleep} from 'node:timers/promises';
import assert from 'node:assert/strict';

const dir=mkdtempSync(tmpdir()+'/schema-ui-');
const chrome=spawn('google-chrome',['--headless','--disable-background-networking','--no-first-run',
  '--user-data-dir='+dir,'--remote-debugging-pipe','about:blank'],{stdio:['ignore','ignore','inherit','pipe','pipe']});
let id=0,sessionId,buffer='';
const pending=new Map();
chrome.stdio[4].setEncoding('utf8').on('data',chunk=>{
  buffer+=chunk;
  while(buffer.includes('\0')){
    const i=buffer.indexOf('\0'), msg=JSON.parse(buffer.slice(0,i));
    buffer=buffer.slice(i+1);
    pending.get(msg.id)?.(msg);
    pending.delete(msg.id);
  }
});
function send(method,params={}){
  return new Promise((ok,fail)=>{
    pending.set(++id,msg=>msg.error?fail(Error(msg.error.message)):ok(msg.result));
    chrome.stdio[3].write(JSON.stringify({id,sessionId,method,params})+'\0');
  });
}
async function js(expression){
  const r=await send('Runtime.evaluate',{expression,returnByValue:true,awaitPromise:true});
  if(r.exceptionDetails) throw Error(r.exceptionDetails.exception?.description||r.exceptionDetails.text);
  return r.result.value;
}
async function waitFor(fn){
  for(let i=0;i<100;i++){
    if(await fn()) return;
    await sleep(50);
  }
  throw Error('Timed out waiting for '+fn);
}
async function load(report,ontology){
  await js('$("import").click()');
  const {root}=await send('DOM.getDocument');
  for(const [selector,file] of [['#reportFile',report],['#modelFile',ontology]]){
    if(!file) continue;
    const {nodeId}=await send('DOM.querySelector',{nodeId:root.nodeId,selector});
    await send('DOM.setFileInputFiles',{nodeId,files:[resolve(file)]});
  }
  await js('$("load").onclick()');
  assert.equal(await js('$("error").textContent'),'');
}
let lab;
const timeout=setTimeout(()=>chrome.kill(),30000);
try{
  const {targetId}=await send('Target.createTarget',{url:'about:blank'});
  ({sessionId}=await send('Target.attachToTarget',{targetId,flatten:true}));
  await send('Browser.setDownloadBehavior',{behavior:'allow',downloadPath:dir});
  await send('Page.navigate',{url:pathToFileURL(resolve('dashboard/index.html')).href});
  await waitFor(()=>js('document.querySelectorAll("tbody tr").length===6'));
  assert.deepEqual(await js('[...document.querySelectorAll(".number")].map(n=>n.textContent)'),['18','12','6','0']);
  assert.equal(await js('$("rows").querySelector("button").click();$("detail").textContent.includes("Model request")'),true);
  await js('$("inspector").close();$("outcome").value="server_error";filter()');
  assert.equal(await js('filtered.length'),2);
  await load('target/dashboard-demo.json','target/dashboard-model.json');
  assert.equal(await js('linked'),true);
  await js('$("export").click()');
  const file=dir+'/conformance-report.json';
  await waitFor(()=>existsSync(file));
  assert.equal(readFileSync(file,'utf8'),readFileSync('target/dashboard-demo.json','utf8'));
  await load(null,'target/interval-model-final.json');
  assert.equal(await js('linked'),false);
  assert.equal(await js('$("rule").value="17";$("rule").onchange();$("reason").textContent.includes("equalOperands")'),true);
  await send('Emulation.setDeviceMetricsOverride',{width:375,height:812,deviceScaleFactor:1,mobile:true});
  assert.equal(await js('document.documentElement.scrollWidth<=375'),true);
  await js('$("overviewTab").click()');
  assert.equal(await js('document.documentElement.scrollWidth<=375'),true);
  await js('$("import").click()');
  const {root}=await send('DOM.getDocument');
  const {nodeId}=await send('DOM.querySelector',{nodeId:root.nodeId,selector:'#reportFile'});
  await send('DOM.setFileInputFiles',{nodeId,files:[resolve('target/dashboard-model.json')]});
  await js('$("load").onclick()');
  assert.equal(await js('Boolean($("error").textContent) && report.total===18'),true);
  await js('$("files").close()');
  if(existsSync('target/extended.json') && !JSON.parse(readFileSync('target/extended.json')).coverage){
    await load('target/extended.json');
    assert.equal(await js('$("charts").textContent.includes("Unavailable")'),true);
  }
  if(process.argv.includes("--lab")){
    await load(null,"target/final-profile-model.json");
    assert.equal(await js('$("meta").textContent.includes("PUT /profiles")'),true);
    assert.equal(await js('document.querySelectorAll("#knowledge details select").length>0'),true);
    await js('const traceChoice=document.querySelector("#knowledge details select");traceChoice.selectedIndex=1;traceChoice.onchange()');
    assert.equal(await js('$("reason").textContent.includes("Linked predicates")'),true);
    lab=spawn(resolve("target/debug/app"),[],{stdio:["ignore","pipe","inherit"]});
    const url=await new Promise(ok=>lab.stdout.once("data",d=>ok(d.toString().trim())));
    assert.match(url,/^http:\/\/127\.0\.0\.1:\d+\/$/);
    await send("Page.navigate",{url});
    await waitFor(()=>js('document.getElementById("labTab")?.hidden===false'));
    assert.equal(await js('fetch("/api/status").then(r=>r.status)'),403);
    assert.equal(await js('fetch("/api/run",{method:"POST",headers:{"X-Schema-Lab":"1","Content-Type":"application/json"},body:JSON.stringify({target:"other"})}).then(r=>r.status)'),422);
    await js('$("labTab").onclick()');
    await js('$("budget").value=80;$("rate").value=10;$("run").onclick()');
    await waitFor(()=>js('$("progress").value>0'));
    await js('$("stop").onclick()');
    assert.equal(await js('$("message").textContent'),"stopped");
    const doc=await send("DOM.getDocument");
    const input=await send("DOM.querySelector",{nodeId:doc.root.nodeId,selector:"#specFile"});
    await send("DOM.setFileInputFiles",{nodeId:input.nodeId,files:[resolve("ranges.yaml")]});
    await waitFor(()=>js('$("preset").value==="custom"'));
    await js('$("budget").value=19;$("rate").value=100;$("run").onclick()');
    await waitFor(()=>js('!$("lab").open'));
    assert.deepEqual(await js('[report.path,report.faults,report.total,linked]'),["/ranges",2,19,true]);
    await js('$("rows").querySelector("button").click();$("detail").lastElementChild.click()');
    assert.equal(await js('$("reason").textContent.includes("Observed evidence")'),true);
    await js('$("labTab").onclick()');
    await js('$("strategy").value="random";$("service").value="correct";$("run").onclick()');
    await waitFor(()=>js('!$("lab").open'));
    assert.deepEqual(await js('[report.strategy,report.faults,linked,$("history").children.length]'),["random",0,true,2]);
    await js('$("labTab").onclick()');
    await js('$("history").lastElementChild.click()');
    assert.equal(await js('report.strategy'),"ontology");
    await js('$("experiments").onclick()');
    assert.equal(await js('$("plots").querySelectorAll("progress").length'),6);
  }
  console.log('Dashboard smoke checks passed');
}finally{
  lab?.kill();
  clearTimeout(timeout);
  chrome.kill();
}
