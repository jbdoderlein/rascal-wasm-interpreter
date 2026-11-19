module RelationSources
import salix::util::LCS;
import salix::Node;
import salix::Core;
import salix::HTML;
import salix::Index;

bool integersEqual(int a,int b)=a==b;
bool lcsDiff() {
  LCSMatrix matrix=lcsMatrix([1,2],[1,3],integersEqual);
  return matrix[2][2]==1
    && getDiff(matrix,[1,2],[1,3],2,2,integersEqual)==[same(1,1),remove(2,1),add(3,1)];
}
bool indexDocument() {
  switchTo("source-index");
  Node doc=render(7,withIndex("Counter","source-index",void(int n){span("<n>");}));
  switchFrom("source-index");
  return doc.tagName=="html"
    && doc.kids[0].tagName=="head"
    && doc.kids[0].kids[0].kids[0].contents=="Counter"
    && doc.kids[1].tagName=="body"
    && doc.kids[1].kids[0].kids[0].contents=="7";
}
