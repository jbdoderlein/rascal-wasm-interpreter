'use strict';
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
module.exports=function checkNodes(request,reset) {
  let checks=0;
  const suite=JSON.parse(fs.readFileSync(path.join(__dirname,'fixtures/node-checks.json')));
  for(const group of suite.groups) {
    reset();
    for(const test of group.cases) {
      const source=`test:///repl/${test.name}`;
      const actual=request({source,code:test.code});
      if(test.error) {
        assert.equal(actual.diagnostic?.kind,test.error,`${test.name}: ${JSON.stringify(actual)}`);
        if(test.referenceLocation) {
          const match=/^\|(.+?)\|\((\d+),(\d+),/.exec(test.referenceLocation);
          assert.equal(actual.diagnostic.location.source,match[1],test.name);
          assert.equal(actual.diagnostic.location.offset,Number(match[2]),test.name);
          assert.equal(actual.diagnostic.location.length,Number(match[3]),test.name);
        }
      } else {
        assert.equal(actual.diagnostic,null,JSON.stringify(actual));
        assert.equal(actual.value,test.value,test.name);
      }
      checks++;
    }
  }
  reset();return checks;
};
