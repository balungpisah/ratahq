from browser import *
S=json.loads((OUT/'journey-state.json').read_text());C=S['sessions']['consumer']
fill({'consumer-subject':S['subject'],'consumer-projection-grant':'owner-grant-remediation-00000001','consumer-purpose':'living_record','consumer-recipient':'integration-001','consumer-passport-limit':'50'},C)
js('window.auditResponses=[]',C);click('consumer-projection-submit',C)
wait('window.auditResponses.some(r=>r.path==="/consumer/projection")',C)
r=js('window.auditResponses.find(r=>r.path==="/consumer/projection")',C);assert r['status']==200,r
first=json.loads(r['body']);assert len(first['signals'])==50,first.keys()
content=js('document.getElementById("consumer-passport-results").innerText',C)
assert len(content)>480 and 'browser evidence browser evidence' in content
js('window.auditResponses=[]',C);click('consumer-passport-next',C)
wait('window.auditResponses.some(r=>r.path==="/consumer/projection")',C)
r=js('window.auditResponses.find(r=>r.path==="/consumer/projection")',C);assert r['status']==200,r
second=json.loads(r['body']);assert second['signals'] and second['next_cursor'] is None
ids=lambda page:{row['claim']['claim_id'] for row in page['signals']}
assert not ids(first)&ids(second)
# Download must contain the complete actual response, not the displayed summary.
js('(()=>{const original=URL.createObjectURL;URL.createObjectURL=blob=>{window.projectionBlob=blob;return original.call(URL,blob)};return true})()',C)
click('consumer-projection-download',C);downloaded=json.loads(js('window.projectionBlob.text()',C));assert downloaded==second
record('B01-complete-paginated-projection',{'pages':[len(first['signals']),len(second['signals'])],'full_text_characters':len(content),'long_statement_preserved':True,'download_equals_response':True})
# Failed next request must reset state, with actual successful prior pages in place.
js('(()=>{const original=window.fetch;window.fetch=(...args)=>String(args[0])==="/consumer/projection"?Promise.reject(new TypeError("synthetic offline")):original(...args);return true})()',C)
click('consumer-passport-previous',C)
wait('document.getElementById("consumer-passport-cursor").value==="" && document.getElementById("consumer-passport-next").disabled',C)
record('B19-live-pagination-error',read(['consumer-passport-cursor','consumer-passport-next','consumer-passport-previous','consumer-passport-page-status'],C))
print('PROJECTION_JOURNEY_OK')
