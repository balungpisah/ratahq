"""Restore the disposable DB into a second DB and compare retained business/status data."""
from browser import *
import hashlib
container=ENV['container'];name='browser_remediation_restore'
def sql(database,statement):
 r=subprocess.run(['docker','exec','-i',container,'psql','-U','postgres','-d',database,'-X','-A','-t','-q','-v','ON_ERROR_STOP=1'],input=statement,text=True,capture_output=True,check=True)
 return r.stdout.strip()
# Aggregate digests provide exact comparison without copying applicant PII or proof material into evidence.
query="""SELECT json_build_object(
 'history_count',(SELECT count(*) FROM business_history),
 'history_digest',(SELECT md5(coalesce(string_agg(event::text, '' ORDER BY operator_principal,event_position),'')) FROM business_history),
 'archive_count',(SELECT count(*) FROM registration_archives),
 'archive_digest',(SELECT md5(coalesce(string_agg(archive::text, '' ORDER BY operator_principal,request_id),'')) FROM registration_archives),
 'challenge_count',(SELECT count(*) FROM status_challenges),
 'challenge_digest',(SELECT md5(coalesce(string_agg(row_to_json(c)::text, '' ORDER BY operator_principal,challenge_id),'')) FROM status_challenges c));"""
before=json.loads(sql('browser_remediation',query))
assert before['history_count']>0 and before['archive_count']>0,before
with tempfile.TemporaryFile() as backup:
 subprocess.run(['docker','exec',container,'pg_dump','-U','postgres','-Fc','browser_remediation'],stdout=backup,check=True)
 backup.seek(0)
 sql('postgres','CREATE DATABASE '+name+';')
 try:
  subprocess.run(['docker','exec','-i',container,'pg_restore','-U','postgres','-d',name,'--exit-on-error'],stdin=backup,check=True,capture_output=True)
  restored=json.loads(sql(name,query));assert restored==before,(before,restored)
 finally:sql('postgres','DROP DATABASE '+name+';')
record('backup-restore-history-status',{'original':before,'restored':restored,'comparison':'exact serialized row digests','application_restarted_on_restored_database':False})
print('BACKUP_RESTORE_DATA_OK')
