import static com.kms.katalon.core.testobject.ObjectRepository.findTestObject
import com.kms.katalon.core.webui.keyword.WebUiBuiltInKeywords as WebUI

WebUI.navigateToUrl('https://app.example.test/login')
WebUI.setText(findTestObject('Object Repository/LoginPage/input_Email'), 'tester@example.test')
WebUI.setEncryptedText(findTestObject('Object Repository/LoginPage/input_Password'), 'iGDxf8hSRT4=')
WebUI.click(findTestObject('Object Repository/LoginPage/btn_Login'))
WebUI.verifyElementVisible(findTestObject('Object Repository/LoginPage/btn_Login'))
