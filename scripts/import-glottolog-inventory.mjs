#!/usr/bin/env node
/**
 * Refresh the Glottolog discovery snapshot.
 * Developer-only maintenance; never run at customer install or runtime.
 * Requires the explicit --refresh-glottolog-v5.4 flag.
 */
import { createHash } from "node:crypto";
import { mkdir, rm, writeFile } from "node:fs/promises";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const CONFIRMATION="--refresh-glottolog-v5.4";
if(process.argv[2]!==CONFIRMATION||process.argv.length!==3){
 console.error("Refusing source download. Expected "+CONFIRMATION);
 process.exitCode=2;
}else{
 await main();
}
async function main(){
 const sources=[
  {path:"cldf/languages.csv",url:"https://raw.githubusercontent.com/glottolog/glottolog-cldf/v5.4/cldf/languages.csv",sha1:"ae726f85d573b462c0ab95d9c83c63f3e8faa17a"},
  {path:"cldf/values.csv",url:"https://raw.githubusercontent.com/glottolog/glottolog-cldf/v5.4/cldf/values.csv",sha1:"ac9258f5371765310f44bcb883f99bbf3cfe3508"}
 ];
 const texts=new Map();
 for(const source of sources){
  const response=await fetch(source.url,{redirect:"follow"});
  if(!response.ok)throw new Error(source.path+": HTTP "+response.status);
  if(new URL(response.url).hostname!=="raw.githubusercontent.com")throw new Error("Unexpected source host");
  const bytes=Buffer.from(await response.arrayBuffer());
  const hash=createHash("sha1").update(Buffer.from("blob "+bytes.length+"\0")).update(bytes).digest("hex");
  if(hash!==source.sha1)throw new Error("Pinned Git blob SHA-1 mismatch: "+source.path);
  texts.set(source.path,bytes.toString("utf8"));
 }
 const languoids=parseCsv(texts.get("cldf/languages.csv"));
 const values=parseCsv(texts.get("cldf/values.csv"));
 if(languoids.length!==27275||values.length!==181251)throw new Error("Unexpected source row totals");
 const categoryById=new Map(values.filter(x=>x.Parameter_ID==="category").map(x=>[x.Language_ID,x.Value]));
 const ids=new Set(),levels={},categories={},records=[];
 for(const row of languoids){
  if(!row.ID||ids.has(row.ID))throw new Error("Duplicate or missing Glottocode: "+row.ID);
  ids.add(row.ID);
  const category=categoryById.get(row.ID);
  if(!category)throw new Error("Missing category: "+row.ID);
  if(!row.Name||!["family","language","dialect"].includes(row.Level))throw new Error("Invalid languoid: "+row.ID);
  const item={glottocode:row.ID,name:row.Name,level:row.Level,category};
  levels[item.level]=(levels[item.level]||0)+1;
  categories[category]=(categories[category]||0)+1;
  if(row.Macroarea)item.macroareas=row.Macroarea.split(";").filter(Boolean);
  if(row.Countries)item.countries=row.Countries.split(";").filter(Boolean);
  if(row.Family_ID)item.family_glottocode=row.Family_ID;
  if(row.Language_ID)item.parent_language_glottocode=row.Language_ID;
  if(row.First_Year_Of_Documentation)item.first_year_documented=Number(row.First_Year_Of_Documentation);
  if(row.Last_Year_Of_Documentation)item.last_year_documented=Number(row.Last_Year_Of_Documentation);
  if(row.Is_Isolate==="true"||row.Is_Isolate==="false")item.is_isolate=row.Is_Isolate==="true";
  records.push(item);
 }
 records.sort((a,b)=>a.glottocode.localeCompare(b.glottocode));
 for(const item of records){
  if(item.family_glottocode&&!ids.has(item.family_glottocode))throw new Error("Unknown family reference");
  if(item.parent_language_glottocode&&!ids.has(item.parent_language_glottocode))throw new Error("Unknown parent-language reference");
 }
 const root=resolve(dirname(fileURLToPath(import.meta.url)),"..");
 const dataDir=resolve(root,"data/glottolog-languoid-inventory");
 await rm(dataDir,{recursive:true,force:true});
 await mkdir(dataDir,{recursive:true});
 const recordFiles=[];
 for(let start=0;start<records.length;start+=2000){
  const subset=records.slice(start,start+2000);
  const fileName="records-"+String(recordFiles.length+1).padStart(3,"0")+".json";
  await writeFile(resolve(dataDir,fileName),JSON.stringify(subset)+"\n","utf8");
  recordFiles.push({path:"data/glottolog-languoid-inventory/"+fileName,record_count:subset.length});
 }
 const manifest={
  schema_version:1,
  source:{
   dataset:"Glottolog 5.4",version:"5.4",release_date:"2026-11-10",
   citation:"Hammarström, Harald & Forkel, Robert & Haspelmath, Martin & Bank, Sebastian. 2026. Glottolog 5.4. Leipzig: Max Planck Institute for Evolutionary Anthropology.",
   license:"CC BY 4.0",license_url:"https://creativecommons.org/licenses/by/4.0/",
   dataset_url:"https://github.com/glottolog/glottolog-cldf/tree/v5.4/cldf",
   release_url:"https://github.com/glottolog/glottolog-cldf/releases/tag/v5.4",
   source_files:sources.map(x=>({path:x.path,git_blob_sha1:x.sha1})),
   transformation:"Joined Glottolog Level and Category by Glottocode. Retained names, Glottocodes, categories, hierarchy links, macroareas, country codes and documentation dates. Omitted ISO 639-3 code columns, coordinates and bibliography rows. Discovery index only; not an ASR support list or BCP 47 registry."
  },
  counts:{
   record_count:records.length,
   level_counts:sortObject(levels),
   category_counts:sortObject(categories),
   spoken_l1_language_count:categories.Spoken_L1_Language||0,
   sign_language_count:categories.Sign_Language||0,
   dialect_count:levels.dialect||0
  },
  record_files:recordFiles
 };
 await writeFile(resolve(root,"data/glottolog-languoid-inventory.json"),JSON.stringify(manifest,null,2)+"\n","utf8");
 console.log("Wrote "+records.length+" Glottolog records across "+recordFiles.length+" shards.");
}
function parseCsv(source){
 const rows=[];let row=[],field="",quoted=false;
 for(let i=0;i<source.length;i++){
  const c=source[i];
  if(quoted){
   if(c==='"'&&source[i+1]==='"'){field+='"';i++;}
   else if(c==='"')quoted=false;
   else field+=c;
  }else if(c==='"')quoted=true;
  else if(c===","){row.push(field);field="";}
  else if(c==="\n"){row.push(field.replace(/\r$/,""));rows.push(row);row=[];field="";}
  else field+=c;
 }
 if(quoted)throw new Error("Unterminated CSV field");
 if(field||row.length){row.push(field.replace(/\r$/,""));rows.push(row);}
 const headers=rows.shift();
 if(!headers)throw new Error("Missing CSV header");
 return rows.filter(r=>r.some(v=>v!=="")).map(r=>Object.fromEntries(headers.map((h,i)=>[h,r[i]??""]));
}
function sortObject(object){return Object.fromEntries(Object.entries(object).sort(([a],[b])=>a.localeCompare(b)));}
